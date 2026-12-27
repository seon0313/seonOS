#!/usr/bin/env python3
"""만든 ISO 를 가상 머신에서 켜고 설치해 본다. ISO 는 손대지 않은 그대로 쓴다.

    iso/test/vm.py iso/out/seonOS-....iso            빈 디스크에 설치하고, ISO 없이 켜서, 로그인하고, 인터넷까지
    iso/test/vm.py ISO --case beside                 Windows 처럼 나뉜 디스크의 빈 공간에
    iso/test/vm.py ISO --case fail                   복사하는 중에 디스크가 고장
    iso/test/vm.py ISO --firmware bios               옛 방식으로 켜기 (x86_64)

필요한 것: qemu-system-x86 / qemu-system-arm, ovmf / qemu-efi-aarch64, python3-pexpect.
이 컴퓨터의 디스크는 쓰지 않는다. 가상 디스크는 --work 폴더의 파일이다.

안을 들여다보는 법: systemd 는 가상 머신이 건네는 "자격 증명"을 읽는다. 직렬 포트에 루트 셸을 여는 것을 그렇게 부탁하므로
ISO 에 시험용 뒷문이 필요 없다. 진짜 컴퓨터에서는 아무도 건네지 않는다.
"""
import argparse, base64, json, os, re, shutil, socket, subprocess, sys, time
import pexpect, pexpect.fdpexpect

PROMPT = "seon-test#"


class VM:
    def __init__(self, arch, work, disks=(), iso=None, firmware="uefi", name="vm", vars_file=None, memory=3072, usb=False, display="virtio"):
        self.arch, self.work, self.name = arch, work, name
        os.makedirs(work, exist_ok=True)
        self.path = lambda f: os.path.join(work, f"{name}-{f}")
        for f in ("qmp", "serial"):
            if os.path.exists(self.path(f)):
                os.unlink(self.path(f))
        kvm = os.access("/dev/kvm", os.W_OK) and os.uname().machine == arch
        cmd = [f"qemu-system-{arch}", "-m", str(memory), "-smp", "4", "-display", "sdl,gl=on" if display == "gl" else "none", "-no-reboot",
               "-accel", "kvm" if kvm else "tcg,thread=multi", "-cpu", "host" if kvm else "max" if arch == "x86_64" else "cortex-a72",
               "-qmp", f"unix:{self.path('qmp')},server,nowait",
               "-chardev", f"socket,id=s0,path={self.path('serial')},server=on,wait=off,logfile={self.path('serial.log')}", "-serial", "chardev:s0",
               "-device", "virtio-rng-pci", "-device", "qemu-xhci", "-device", "usb-kbd", "-device", "usb-tablet",
               "-nic", "user,model=virtio-net-pci"]
        if arch == "aarch64":
            cmd += ["-machine", "virt,gic-version=3", "-device", f"virtio-gpu{'-gl' if display == 'gl' else ''}-pci,xres=1280,yres=800"]
            code, template, tty = "/usr/share/AAVMF/AAVMF_CODE.no-secboot.fd", "/usr/share/AAVMF/AAVMF_VARS.fd", "ttyAMA0"
        else:
            cmd += ["-machine", "q35"] + {"virtio": ["-vga", "none", "-device", "virtio-vga,xres=1280,yres=800"], "std": ["-vga", "std"],
                                         "gl": ["-vga", "none", "-device", "virtio-vga-gl,xres=1280,yres=800"]}[display]
            code, template, tty = "/usr/share/OVMF/OVMF_CODE_4M.fd", "/usr/share/OVMF/OVMF_VARS_4M.fd", "ttyS0"
        if firmware == "uefi":
            self.vars = vars_file or self.path("vars.fd")
            if not os.path.exists(self.vars):
                shutil.copy(template, self.vars)
            cmd += ["-drive", f"if=pflash,format=raw,readonly=on,file={code}", "-drive", f"if=pflash,format=raw,file={self.vars}"]
        shell = f"io.systemd.credential:getty.ttys.serial={tty}", "io.systemd.credential:agetty.autologin=root"
        for c in shell:
            cmd += ["-smbios", f"type=11,value={c}"]
        for i, d in enumerate(disks):
            cmd += ["-drive", f"if=none,id=d{i},{d}", "-device", f"virtio-blk-pci,drive=d{i},id=disk{i},serial=DISK{i},bootindex={i + 2}"]
        if iso:
            if usb:
                cmd += ["-drive", f"if=none,id=iso,format=raw,readonly=on,file={iso}", "-device", "usb-storage,drive=iso,removable=on,bootindex=1"]
            else:
                cmd += ["-drive", f"if=none,id=iso,format=raw,media=cdrom,readonly=on,file={iso}", "-device", "virtio-scsi-pci", "-device", "scsi-cd,drive=iso,bootindex=1"]
        self.log = open(self.path("qemu.log"), "w")
        env = dict(os.environ)
        self.screen = None
        if display == "gl":
            # 게스트의 그림을 바깥 GL 이 그린다. 실제 그래픽 카드의 길과 비슷하고, TCG 안에서 그리는 것보다 훨씬 빠르다
            r, w = os.pipe()
            self.screen = subprocess.Popen(["Xvfb", "-displayfd", str(w), "-screen", "0", "1920x1120x24", "-nolisten", "tcp"], pass_fds=[w], stdout=self.log, stderr=self.log)
            os.close(w)
            env["DISPLAY"] = ":" + os.fdopen(r).readline().strip()
            self.display = env["DISPLAY"]
        self.process = subprocess.Popen(cmd, stdout=self.log, stderr=self.log, env=env)
        self.began = time.time()
        self.qmp = self._connect("qmp").makefile("rw")
        self.qmp.readline()
        self.ask("qmp_capabilities")
        self.wire = self._connect("serial")
        self.serial = pexpect.fdpexpect.fdspawn(self.wire, encoding="utf-8", codec_errors="replace", timeout=60)

    def _connect(self, which):
        for _ in range(100):
            try:
                s = socket.socket(socket.AF_UNIX)
                s.connect(self.path(which))
                return s
            except OSError:
                if self.process.poll() is not None:
                    raise SystemExit(open(self.path("qemu.log")).read())
                time.sleep(0.1)
        raise SystemExit("qemu 에 연결하지 못했다")

    def ask(self, what, **args):
        self.qmp.write(json.dumps({"execute": what, "arguments": args}) + "\n")
        self.qmp.flush()
        while True:
            answer = json.loads(self.qmp.readline())
            if "event" not in answer:
                if "error" in answer:
                    raise RuntimeError(answer["error"])
                return answer["return"]

    def shot(self, name):
        path = os.path.join(self.work, name + ".png")
        if self.screen:
            subprocess.run(["import", "-display", self.display, "-window", "root", "-crop", "1280x800+640+320", "+repage", path], check=True)
            return path
        self.ask("screendump", filename=path, format="png")
        time.sleep(0.5)
        return path

    def key(self, *keys):
        self.ask("send-key", keys=[{"type": "qcode", "data": k} for k in keys], **{"hold-time": 5})
        time.sleep(0.6)

    def type(self, text):
        for c in text:
            self.key(*({"-": ["minus"], " ": ["spc"], "\n": ["ret"], "/": ["slash"], ".": ["dot"]}.get(c) or (["shift", c.lower()] if c.isupper() else [c])))

    def shell(self, limit=600):
        """루트 셸이 뜰 때까지"""
        until = time.time() + limit
        while time.time() < until:
            if self.process.poll() is not None:
                raise SystemExit("가상 머신이 꺼졌다: " + open(self.path("qemu.log")).read())
            self.serial.send("\r")
            if self.serial.expect([r"root@[^\r\n]*[#\$] ?", pexpect.TIMEOUT], timeout=5) == 0:
                self.serial.send(f"unset PROMPT_COMMAND PS0; bind 'set enable-bracketed-paste off'; export TERM=dumb PAGER=cat SYSTEMD_COLORS=0 LC_ALL=C.UTF-8; stty -echo cols 4000; PS1='{PROMPT}'\r")
                self.serial.expect(re.escape(PROMPT) + r"$", timeout=60)
                return time.time() - self.began
        raise SystemExit(f"{limit}초 안에 뜨지 않았다. {self.shot('stuck')}")

    def run(self, command, timeout=120, check=True):
        mark = f"_{time.time_ns()}_"
        self.serial.send(f"{command}; echo {mark}$?\r")
        self.serial.expect(mark + r"(\d+)\r?\n", timeout=timeout)
        out, code = self.serial.before.replace("\r\n", "\n"), int(self.serial.match[1])
        self.serial.expect(re.escape(PROMPT))
        if check and code:
            raise SystemExit(f"실패({code}): {command}\n{out}")
        return out if check else (code, out)

    def put(self, path, text):
        data = base64.b64encode(text.encode()).decode()
        self.run(f": > /tmp/put")
        for i in range(0, len(data), 900):
            self.run(f"echo -n {data[i:i + 900]} >> /tmp/put")
        self.run(f"base64 -d /tmp/put > {path}")

    def off(self, limit=180):
        self.serial.send("systemctl poweroff\r")
        end = time.time() + limit
        while self.process.poll() is None:
            if time.time() > end:
                self.process.kill()
                raise SystemExit("꺼지지 않는다")
            # 직렬 선을 읽어 주지 않으면 커널이 마지막 말을 쓰다가 멈춘다
            try:
                self.serial.expect(pexpect.TIMEOUT, timeout=1)
            except pexpect.EOF:
                self.process.wait(20)

    def kill(self):
        if self.process.poll() is None:
            self.process.kill()
            self.process.wait()


def say(*words):
    print(time.strftime("%H:%M:%S"), *words, flush=True)


# ── 시험 ────────────────────────────────────────────────────────

G = 1 << 30
USER, PASSWORD = "seon", "test-pw 1"


def disk_file(path, size):
    if os.path.exists(path):
        os.unlink(path)
    subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", path, str(size)], check=True)
    return f"file={path},format=qcow2,discard=unmap"


def like_windows(vm):
    """Windows 가 깔린 디스크처럼: EFI, MSR, NTFS 가 들어 있고 뒤가 비었다. EFI 에는 Windows 부팅 프로그램 자리의 파일"""
    vm.put("/tmp/table", "label: gpt\nsize=100MiB, type=U\nsize=16MiB, type=E3C9E316-0B5C-4DB8-817D-F92DF00215AE\nsize=12GiB, type=EBD0A0A2-B9E5-4433-87C0-68B6B72699C7, name=\"Basic data partition\"\n")
    vm.run("sfdisk -q /dev/vda < /tmp/table && udevadm settle && mkfs.fat -F32 /dev/vda1 >/dev/null && mkdir -p /tmp/e && mount /dev/vda1 /tmp/e && mkdir -p /tmp/e/EFI/Microsoft/Boot /tmp/e/EFI/Boot && echo windows > /tmp/e/EFI/Microsoft/Boot/bootmgfw.efi && echo windows > /tmp/e/EFI/Boot/bootx64.efi && umount /tmp/e")
    # 이 ISO 에는 NTFS 를 만드는 도구가 없다. 내용이 바뀌는지만 보면 되므로 앞뒤에 표식을 적는다
    vm.run("printf 'NTFS-CONTENT' | dd of=/dev/vda3 bs=1M seek=1 conv=notrunc status=none; printf 'NTFS-END' | dd of=/dev/vda3 bs=1M seek=12287 conv=notrunc status=none; sync")
    return WINDOWS_SUMS


WINDOWS_SUMS = "sfdisk -d /dev/vda | grep -E '^/dev/vda[123] ' ; sha256sum /dev/vda2 ; dd if=/dev/vda3 bs=1M skip=1 count=1 status=none | sha256sum; dd if=/dev/vda3 bs=1M skip=12287 status=none | sha256sum; mkdir -p /tmp/e; mount -o ro /dev/vda1 /tmp/e; cat /tmp/e/EFI/Microsoft/Boot/bootmgfw.efi /tmp/e/EFI/Boot/bootx64.efi; umount /tmp/e"


def install(vm, how, limit=2400):
    disk = next(d for d in json.loads(vm.run("seon-install disks").strip().splitlines()[-1]) if d["path"] == "/dev/vda")
    say("디스크:", {k: disk[k] for k in ("name", "size", "systems", "free", "refused")})
    settings = "blur = true\nanimations = true\nscale = 1\nbuttons = right\nmode = light\nwallpaper = leaves\ninput_method = seon-ime\n"
    plan = dict(disk=disk["path"], id=disk["id"], how=how, name="홍길동", user=USER, password=PASSWORD, host="seon-test", timezone="Asia/Seoul", settings=settings)
    vm.put("/tmp/plan", json.dumps(plan, ensure_ascii=False) + "\n")
    began = time.time()
    vm.run("{ (seon-install run < /tmp/plan > /tmp/news 2>&1; echo $? > /tmp/code) & }")
    last = ""
    while time.time() - began < limit:
        time.sleep(5)
        now = vm.run("grep -vF '{\"log\"' /tmp/news | tail -1; cat /tmp/code 2>/dev/null || true").strip()
        if now != last:
            say("  ", now.replace("\n", " → "))
            last = now
        if vm.run("test -e /tmp/code && echo yes || true").strip() == "yes":
            break
    else:
        raise SystemExit("설치가 끝나지 않는다")
    news = vm.run("cat /tmp/news")
    open(os.path.join(vm.work, vm.name + "-news.txt"), "w").write(news)
    assert PASSWORD not in news, "비밀번호가 기록에 남았다"
    say(f"설치 {time.time() - began:.0f}초")
    return json.loads([l for l in news.splitlines() if l.startswith(('{"done"', '{"failed"'))][-1])


def look_at_live(vm, name):
    vm.run("until pgrep -u live seon-panel >/dev/null && pgrep -u live seon-dock >/dev/null; do sleep 1; done", 400)
    time.sleep(15)
    say("켜진 USB:", vm.shot(name))
    healthy(vm)


def healthy(vm):
    failed = vm.run("systemctl --failed --no-legend --plain").strip()
    say("실패한 서비스:", failed or "없음")
    crashed = vm.run("journalctl -b --no-pager -q -p 3 | grep -iE 'dumped core|segfault|panic|oom' | head").strip()
    if failed or crashed:
        print(vm.run("journalctl -b --no-pager -q -p 4 | tail -40"))
    return not failed and not crashed


def online(vm):
    vm.run("nm-online -q -t 60")
    address = vm.run("ip -4 -br addr | grep -v ^lo").strip()
    code, _ = vm.run("getent hosts 10.0.2.2 >/dev/null; ping -c1 -W5 10.0.2.2 >/dev/null", check=False)
    say("인터넷:", address, "| 바깥 연결", "됨" if code == 0 else "안 됨", "|", vm.run("nmcli -g STATE general").strip())
    return code == 0


def first_boot(vm, windows=False):
    """ISO 없이 켜진 새 시스템"""
    say(f"부팅 {vm.shell(900):.0f}초")
    vm.run("test -e /etc/pacman.d/gnupg/.seonos-ready")  # 켜자마자 패키지를 설치할 수 있다
    vm.run("until pgrep -u seon-greeter seon-greeter >/dev/null; do sleep 1; done", 400)
    time.sleep(12)
    say("로그인 화면:", vm.shot(vm.name + "-login"))
    for c in PASSWORD:
        vm.type(c)
    vm.key("ret")
    vm.run(f"for i in $(seq 240); do pgrep -u {USER} seon-panel >/dev/null && pgrep -u {USER} seon-dock >/dev/null && exit_ok=1 && break; sleep 1; done; test -n \"$exit_ok\"", 400)
    time.sleep(15)
    say("바탕화면:", vm.shot(vm.name + "-desktop"))
    good = healthy(vm)
    good &= online(vm)
    left = vm.run("getent passwd live; ls /home /etc/sudoers.d; pacman -Q seonos-live mkinitcpio-archiso squashfs-tools 2>/dev/null; ls /usr/lib/systemd/system/seon-login.service.d 2>/dev/null; true")
    assert "live" not in left, left
    root = vm.run("passwd -S root").split()[1]
    assert root == "L", f"root 계정이 잠기지 않았다: {root}"
    say(vm.run("cat /etc/hostname; lsblk -no NAME,SIZE,FSTYPE,MOUNTPOINTS; df -h / | tail -1; swapon --noheadings; localectl status | head -2; date").strip())
    assert vm.run("stat -c %U /home/seon/.config/seonos/settings.conf").strip() == USER
    return good


def main():
    p = argparse.ArgumentParser()
    p.add_argument("iso")
    p.add_argument("--case", choices=["empty", "beside", "fail", "look"], default="empty")
    p.add_argument("--firmware", choices=["uefi", "bios"], default="uefi")
    p.add_argument("--display", choices=["virtio", "std", "gl"], default="virtio")
    p.add_argument("--usb", action="store_true", help="CD 대신 USB 저장 장치로")
    p.add_argument("--work", default="/tmp/seonos-vm")
    a = p.parse_args()
    arch = "aarch64" if "aarch64" in os.path.basename(a.iso) else "x86_64"
    work = os.path.join(a.work, f"{arch}-{a.firmware}-{a.case}")
    os.makedirs(work, exist_ok=True)
    path = os.path.join(work, "disk.qcow2")
    disk = disk_file(path, 40 * G)
    kinds = dict(arch=arch, work=work, firmware=a.firmware, vars_file=os.path.join(work, "vars.fd"), display=a.display)
    if os.path.exists(kinds["vars_file"]):
        os.unlink(kinds["vars_file"])
    if a.case == "fail":
        # 고장 난 디스크: 가상 디스크 파일을 2GB 짜리 자리에 둔다. 다 차면 그 뒤로 쓰는 것이 모두 오류가 된다 (루트로 실행해야 한다)
        small = os.path.join(work, "small")
        os.makedirs(small, exist_ok=True)
        subprocess.run(["umount", small], stderr=subprocess.DEVNULL)
        subprocess.run(["mount", "-t", "tmpfs", "-o", "size=2g", "tmpfs", small], check=True)
        disk = disk_file(os.path.join(small, "disk.qcow2"), 40 * G) + ",werror=report,rerror=report"
    vm = VM(disks=[disk], iso=a.iso, usb=a.usb, name="live", **kinds)
    try:
        say(f"USB 부팅 {vm.shell():.0f}초, 메모리", vm.run("free -m | awk '/Mem/{print $3\"/\"$2\"MB\"}'").strip())
        look_at_live(vm, "live")
        if a.case == "look":
            return
        before = None
        if a.case != "empty":
            sums = like_windows(vm)
            before = vm.run(sums)

        result = install(vm, "erase" if a.case == "empty" else "free")
        say("결과:", result)
        if before:
            after = vm.run("udevadm settle; " + sums)
            assert before == after, f"있던 것이 바뀌었다\n{before}\n→\n{after}"
            say("있던 파티션과 부팅 프로그램: 그대로")
        if a.case == "fail":
            assert "failed" in result and not result["failed"]["touched"]
            return
        assert "done" in result
        vm.off()
        vm = VM(disks=[disk], name="installed", **kinds)
        good = first_boot(vm)
        vm.off()
        say("통과" if good else "문제 있음")
        sys.exit(0 if good else 1)
    finally:
        vm.kill()
        if a.case == "fail":
            subprocess.run(["umount", small])


if __name__ == "__main__":
    main()
