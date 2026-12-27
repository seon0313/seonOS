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
        cmd = [f"qemu-system-{arch}", "-m", str(memory), "-smp", "4", "-display", "none", "-no-reboot",
               "-accel", "kvm" if kvm else "tcg,thread=multi", "-cpu", "host" if kvm else "max" if arch == "x86_64" else "cortex-a72",
               "-qmp", f"unix:{self.path('qmp')},server,nowait",
               "-chardev", f"socket,id=s0,path={self.path('serial')},server=on,wait=off,logfile={self.path('serial.log')}", "-serial", "chardev:s0",
               "-device", "virtio-rng-pci", "-device", "qemu-xhci", "-device", "usb-kbd", "-device", "usb-tablet",
               "-nic", "user,model=virtio-net-pci"]
        if arch == "aarch64":
            cmd += ["-machine", "virt,gic-version=3", "-device", "virtio-gpu-pci,xres=1280,yres=800"]
            code, template, tty = "/usr/share/AAVMF/AAVMF_CODE.no-secboot.fd", "/usr/share/AAVMF/AAVMF_VARS.fd", "ttyAMA0"
        else:
            cmd += ["-machine", "q35"] + {"virtio": ["-vga", "none", "-device", "virtio-vga,xres=1280,yres=800"], "std": ["-vga", "std"]}[display]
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
        self.process = subprocess.Popen(cmd, stdout=self.log, stderr=self.log)
        self.began = time.time()
        self.qmp = self._connect("qmp").makefile("rw")
        self.qmp.readline()
        self.ask("qmp_capabilities")
        self.serial = pexpect.fdpexpect.fdspawn(self._connect("serial"), encoding="utf-8", codec_errors="replace", timeout=60)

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
        self.ask("screendump", filename=path, format="png")
        time.sleep(0.5)
        return path

    def key(self, *keys):
        self.ask("send-key", keys=[{"type": "qcode", "data": k} for k in keys], **{"hold-time": 80})
        time.sleep(0.25)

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
                self.serial.send(f"unset PROMPT_COMMAND; bind 'set enable-bracketed-paste off'; export TERM=dumb PAGER=cat SYSTEMD_COLORS=0 LC_ALL=C.UTF-8; stty -echo cols 4000; PS1='{PROMPT}'\r")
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
        try:
            self.serial.send("systemctl poweroff\r")
            self.process.wait(limit)
        except subprocess.TimeoutExpired:
            self.process.kill()
            raise SystemExit("꺼지지 않는다")

    def kill(self):
        if self.process.poll() is None:
            self.process.kill()
            self.process.wait()


def say(*words):
    print(time.strftime("%H:%M:%S"), *words, flush=True)
