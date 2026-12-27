//! 설치하기. 순서: 디스크 준비 → 파일 복사 → 시동 설정 → 사용자 설정.
//!
//! - 복사하는 것은 지금 켜져 있는 바로 그 시스템의 그림이라 인터넷이 필요 없고, 켜서 본 것과 설치한 것이 같다
//! - 중간에 실패하면 붙인 것을 모두 떼고, 빈 공간에 설치하던 것이면 만든 파티션도 지워 처음으로 돌려놓는다
//! - 비밀번호는 표준 입력으로만 넘긴다. 명령줄, 기록, 파일에 남지 않는다

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::{disks, live, sh, Disk, Failed, How, News, Plan, Step};

const TARGET: &str = "/run/seon-install/target";
const EFI: &str = "/run/seon-install/target/boot/efi";
/// 켜진 ISO 의 계정. 설치한 시스템에서는 지운다 (iso/pkgbuild/seonos-live)
const LIVE_USER: &str = "live";

/// 단계마다 전체의 어디서 어디까지인가
fn span(step: Step) -> (f32, f32) {
    match step {
        Step::Disk => (0.0, 0.04),
        Step::Files => (0.04, 0.80),
        Step::Boot => (0.80, 0.95),
        Step::Settings => (0.95, 1.0),
    }
}

type Done<T = ()> = Result<T, String>;

pub fn run(plan: &Plan, tell: &mut dyn FnMut(News)) {
    let mut job = Job { plan, tell, step: Step::Disk, at: 0.0, touched: false, made: vec![], efi_was_there: true };
    match job.all() {
        Ok(()) => (job.tell)(News::Done(true)),
        Err(why) => {
            job.log(&format!("실패: {why}"));
            job.undo();
            let failed = Failed { step: job.step, why, touched: job.touched };
            (job.tell)(News::Failed(failed));
        }
    }
}

struct Job<'a> {
    plan: &'a Plan,
    tell: &'a mut dyn FnMut(News),
    step: Step,
    at: f32,
    /// 있던 것이 지워졌다
    touched: bool,
    /// 우리가 만든 파티션 (PARTUUID)
    made: Vec<String>,
    /// EFI 파티션에 seonOS 폴더가 전부터 있었나
    efi_was_there: bool,
}

struct Places {
    root: String,
    esp: String,
}

impl Job<'_> {
    fn log(&mut self, line: &str) {
        (self.tell)(News::Log(line.to_owned()));
    }

    fn begin(&mut self, step: Step) {
        self.step = step;
        (self.tell)(News::Step(step));
        self.progress(0.0);
    }

    /// 이 단계 안에서 얼마나 (0~1)
    fn progress(&mut self, part: f32) {
        let (from, to) = span(self.step);
        let at = from + (to - from) * part.clamp(0.0, 1.0);
        if at >= self.at {
            self.at = at;
            (self.tell)(News::Progress(at));
        }
    }

    /// 명령 하나. 무엇을 했는지 기록에 남긴다
    fn sh(&mut self, program: &str, args: &[&str]) -> Done<String> {
        self.log(&format!("$ {program} {}", args.join(" ")));
        sh::read(program, args)
    }

    /// 설치한 시스템 안에서
    fn inside(&mut self, args: &[&str]) -> Done<String> {
        let args: Vec<_> = [TARGET].iter().chain(args).copied().collect();
        self.sh("arch-chroot", &args)
    }

    fn all(&mut self) -> Done {
        self.begin(Step::Disk);
        self.plan.check()?;
        if unsafe { libc::geteuid() } != 0 {
            return Err("루트로 실행해야 한다".into());
        }
        let live = live::find()?;
        if self.plan.user == LIVE_USER || (sh::read("getent", &["passwd", &self.plan.user]).is_ok()) {
            return Err(format!("시스템이 쓰는 계정 이름이다: {}", self.plan.user));
        }
        let disk = disks::list()?.into_iter().find(|d| d.path == self.plan.disk).ok_or("디스크를 찾을 수 없다")?;
        if disk.id != self.plan.id {
            return Err("디스크가 고른 뒤에 바뀌었다".into());
        }
        if let Some(why) = disk.refused {
            return Err(format!("이 디스크에는 설치할 수 없다: {why:?}"));
        }

        let places = self.partition(&disk)?;
        self.progress(0.4);
        self.format(&places)?;
        self.begin(Step::Files);
        self.copy(&live.image)?;
        self.begin(Step::Boot);
        self.fstab(&places)?;
        self.leave_live_behind()?;
        self.progress(0.2);
        self.boot(&disk)?;
        self.begin(Step::Settings);
        self.settings(&disk)?;
        self.progress(0.7);
        self.log("디스크에 모두 적기");
        unsafe { libc::sync() };
        self.sh("umount", &["-R", TARGET])?;
        self.progress(1.0);
        Ok(())
    }

    // ── 디스크 ──────────────────────────────────────────────

    fn partition(&mut self, disk: &Disk) -> Done<Places> {
        let uefi = Path::new("/sys/firmware/efi").exists();
        let esp = disk.parts.iter().find(|p| p.efi).map(|p| p.path.clone());
        let (root, boot) = (uuid()?, uuid()?);
        let mut script = String::new();
        let root_type = if cfg!(target_arch = "aarch64") { "B921B045-1DF0-41C3-AF44-4C6F280D3FAE" } else { "4F68BCE3-E8CD-4DB1-96E7-FBCAF984B709" };
        let mib = |bytes: u64| bytes / disks::MIB;
        let reuse = self.plan.how == How::Free && esp.is_some();
        let args: &[&str];
        match self.plan.how {
            How::Erase => {
                script += "label: gpt\n";
                if cfg!(target_arch = "x86_64") {
                    // GRUB 의 자리. UEFI 로 켰어도 만들어 두어 옛 방식(BIOS)으로도 켜진다
                    script += "size=1MiB, type=21686148-6449-6E6F-744E-656564454649\n";
                }
                script += &format!("size={}MiB, type={}, uuid={boot}, name=EFI\n", mib(disks::ESP), disks::ESP_TYPE);
                script += &format!("type={root_type}, uuid={root}, name=seonOS\n");
                args = &["--wipe", "always", "--wipe-partitions", "always"];
                self.touched = true;
                // 옛 파일 시스템의 흔적이 남으면 다음에 켤 때 헷갈린다
                for p in &disk.parts {
                    self.sh("wipefs", &["-af", &p.path])?;
                }
            }
            How::Free => {
                if !uefi {
                    return Err("UEFI 로 켠 컴퓨터에서만 다른 운영체제 옆에 설치할 수 있다".into());
                }
                let need = disk.free.ok_or("빈 공간이 부족하다")?;
                let sector = sh::read("blockdev", &["--getss", &disk.path])?.trim().parse().unwrap_or(512);
                let (mut start, mut size) = disks::gap(disk.size, sector, &disk.parts);
                if size != need || size < crate::NEEDED {
                    return Err("빈 공간이 고른 뒤에 바뀌었다".into());
                }
                if !reuse {
                    script += &format!("start={}MiB, size={}MiB, type={}, uuid={boot}, name=EFI\n", mib(start), mib(disks::ESP), disks::ESP_TYPE);
                    start += disks::ESP;
                    size -= disks::ESP;
                }
                script += &format!("start={}MiB, size={}MiB, type={root_type}, uuid={root}, name=seonOS\n", mib(start), mib(size));
                args = &["--append", "--wipe-partitions", "always"];
            }
        }
        self.log(&format!("$ sfdisk {} {}\n{}", args.join(" "), disk.path, script.trim()));
        self.made = if reuse { vec![root.clone()] } else { vec![boot.clone(), root.clone()] };
        let said = sh::feed("sfdisk", &[args, &[&disk.path]].concat(), &script)?;
        self.log(said.trim());
        let root = device(&root)?;
        let esp = match esp.filter(|_| reuse) {
            Some(e) => e,
            None => {
                let e = device(&boot)?;
                self.sh("mkfs.fat", &["-F", "32", "-n", "EFI", &e])?;
                e
            }
        };
        Ok(Places { root, esp })
    }

    fn format(&mut self, at: &Places) -> Done {
        self.sh("mkfs.ext4", &["-q", "-F", "-L", "seonOS", &at.root])?;
        fs::create_dir_all(TARGET).map_err(|e| e.to_string())?;
        self.sh("mount", &[&at.root, TARGET])?;
        fs::create_dir_all(EFI).map_err(|e| e.to_string())?;
        self.sh("mount", &["-o", "umask=0077", &at.esp, EFI])?;
        self.efi_was_there = Path::new(EFI).join("EFI/seonOS").exists();
        Ok(())
    }

    // ── 파일 ───────────────────────────────────────────────

    fn copy(&mut self, image: &Path) -> Done {
        let image = image.to_string_lossy().into_owned();
        self.log(&format!("$ unsquashfs {image}"));
        let (mut seen, mut said) = (-1, vec![]);
        let done = sh::follow("unsquashfs", &["-f", "-percentage", "-d", TARGET, &image], |l| match l.parse::<i32>() {
            Ok(n) if n != seen => {
                seen = n;
                self.progress(n as f32 / 100.0);
            }
            Ok(_) => {}
            Err(_) => said.push(l.to_owned()),
        });
        // 디스크가 사라지면 파일마다 한 줄씩 나온다. 처음 몇 줄이면 까닭을 안다
        for l in said.iter().take(20) {
            self.log(l);
        }
        done.map_err(|e| said.first().filter(|_| e.contains("unsquashfs")).map_or(e.clone(), |first| format!("{e} ({first})")))
    }

    // ── 시동 ───────────────────────────────────────────────

    fn fstab(&mut self, at: &Places) -> Done {
        let id = |dev: &str| sh::read("blkid", &["-s", "UUID", "-o", "value", dev]).map(|s| s.trim().to_owned());
        let table = format!(
            "# 파일 시스템                               자리        종류  옵션                 덤프 검사\n\
             UUID={}  /           ext4  rw,relatime          0 1\n\
             UUID={}                             /boot/efi   vfat  rw,relatime,umask=0077,nofail 0 2\n",
            id(&at.root)?,
            id(&at.esp)?
        );
        self.write("etc/fstab", &table)
    }

    /// 켜진 ISO 에만 필요한 것을 지운다: 설치 프로그램, 비밀번호 없는 계정, 자동 로그인
    fn leave_live_behind(&mut self) -> Done {
        // 지우는 김에 initramfs 를 만드는 훅은 막아 둔다. 바로 다음에 우리가 만든다 (두 번 하면 몇 분이 더 걸린다)
        let hook = self.at("etc/pacman.d/hooks/90-mkinitcpio-install.hook");
        let hooks = hook.parent().unwrap_or(Path::new(TARGET)).to_owned();
        fs::create_dir_all(&hooks).and_then(|_| std::os::unix::fs::symlink("/dev/null", &hook)).map_err(|e| format!("{}: {e}", hook.display()))?;
        self.inside(&["pacman", "-Rns", "--noconfirm", "seonos-live"])?;
        fs::remove_file(&hook).and_then(|_| fs::remove_dir(&hooks)).map_err(|e| format!("{}: {e}", hook.display()))?;
        self.inside(&["userdel", "-rf", LIVE_USER])?;
        // 남아 있으면 누구나 들어올 수 있는 컴퓨터가 된다. 지워졌는지 직접 본다
        for left in ["etc/sudoers.d/99-seonos-live", "usr/lib/pam.d/seon-login-live", "usr/bin/seon-install", "home/live"] {
            if self.at(left).exists() {
                return Err(format!("설치 USB 의 것이 남아 있다: {left}"));
            }
        }
        Ok(())
    }

    fn boot(&mut self, disk: &Disk) -> Done {
        let beside = self.plan.how == How::Free;
        let grub = self.read("etc/default/grub")?;
        // 다른 운영체제가 있으면 고르는 메뉴를, 혼자면 바로 켠다 (Esc 를 누르면 메뉴)
        let (style, wait) = if beside { ("menu", 5) } else { ("hidden", 2) };
        let grub: String = grub
            .lines()
            .filter(|l| !l.starts_with("GRUB_TIMEOUT"))
            .map(|l| format!("{l}\n"))
            .chain([format!("GRUB_TIMEOUT_STYLE={style}\nGRUB_TIMEOUT={wait}\n")])
            .collect();
        self.write("etc/default/grub", &grub)?;

        self.log("$ mkinitcpio -P");
        let mut n = 0.0;
        sh::follow("arch-chroot", &[TARGET, "mkinitcpio", "-P"], |l| {
            n += 1.0;
            (self.tell)(News::Log(l.to_owned()));
            self.progress(0.2 + 0.5 * n / (n + 20.0));
        })?;
        self.progress(0.7);

        let uefi = Path::new("/sys/firmware/efi").exists();
        let efi = if cfg!(target_arch = "aarch64") { "--target=arm64-efi" } else { "--target=x86_64-efi" };
        let base = ["grub-install", efi, "--efi-directory=/boot/efi"];
        let named = |extra: &[&'static str]| [&base[..], &["--bootloader-id=seonOS"], extra].concat();
        if !uefi {
            self.inside(&named(&["--no-nvram"]))?;
        } else if let Err(e) = self.inside(&named(&[])) {
            // 부팅 목록에 적는 것을 막아 둔 펌웨어가 있다. 아래의 기본 자리로 켜진다
            self.log(&format!("부팅 목록에 적지 못했다: {e}"));
            self.inside(&named(&["--no-nvram"]))?;
        }
        // 목록이 지워져도 켜지는 기본 자리. 다른 운영체제가 쓰고 있으면 두고
        let fallback = if cfg!(target_arch = "aarch64") { "EFI/BOOT/BOOTAA64.EFI" } else { "EFI/BOOT/BOOTX64.EFI" };
        if !beside || find_any_case(Path::new(EFI), fallback).is_none() {
            self.inside(&[&base[..], &["--removable", "--no-nvram"]].concat())?;
        }
        if cfg!(target_arch = "x86_64") && !beside {
            self.inside(&["grub-install", "--target=i386-pc", &disk.path])?;
        }
        self.progress(0.85);
        let said = self.inside(&["grub-mkconfig", "-o", "/boot/grub/grub.cfg"])?;
        self.log(said.trim());
        let config = self.read("boot/grub/grub.cfg")?;
        if !config.contains("initrd") || !config.contains("linux\t") {
            return Err("부팅 메뉴에 seonOS 가 없다".into());
        }
        Ok(())
    }

    // ── 사용자 설정 ──────────────────────────────────────────

    fn settings(&mut self, disk: &Disk) -> Done {
        let plan = self.plan;
        let (user, home) = (plan.user.as_str(), format!("home/{}", plan.user));
        let zone = format!("/usr/share/zoneinfo/{}", plan.timezone);
        if self.at(&zone[1..]).is_file() {
            self.sh("ln", &["-sf", &zone, &format!("{TARGET}/etc/localtime")])?;
        }
        self.write("etc/hostname", &format!("{}\n", plan.host))?;
        // 켤 때 새로 만들어진다. 컴퓨터마다 달라야 한다
        self.write("etc/machine-id", "uninitialized\n")?;
        self.inside(&["useradd", "-m", "-G", "wheel", "-s", "/bin/bash", "-c", &plan.name, user])?;
        self.log("$ chpasswd");
        sh::feed("arch-chroot", &[TARGET, "chpasswd"], &format!("{user}:{}\n", plan.password))?;

        self.write(&format!("{home}/.config/seonos/settings.conf"), &plan.settings)?;
        self.inside(&["chown", "-R", &format!("{user}:{user}"), &format!("/{home}")])?;
        // 첫 로그인 화면부터 고른 배경과 배율로
        self.write("var/lib/seon-login/look/seonos/settings.conf", &plan.settings)?;
        self.write("var/lib/seon-login/last", user)?;

        // 지금 연결된 와이파이
        let from = Path::new("/etc/NetworkManager/system-connections");
        for f in fs::read_dir(from).into_iter().flatten().flatten() {
            let to = self.at("etc/NetworkManager/system-connections").join(f.file_name());
            fs::copy(f.path(), &to).and_then(|_| fs::set_permissions(&to, fs::Permissions::from_mode(0o600))).map_err(|e| format!("와이파이 옮기기: {e}"))?;
        }
        if disk.systems.iter().any(|s| s == "Windows") && plan.how == How::Free {
            // Windows 는 컴퓨터의 시계를 그 지역 시각으로 본다. 맞추지 않으면 오갈 때마다 시계가 틀어진다
            self.write("etc/adjtime", "0.0 0 0.0\n0\nLOCAL\n")?;
        }
        self.progress(0.3);
        self.signing_keys();
        Ok(())
    }

    /// pacman 이 패키지를 확인하는 키. 처음 켤 때 만들면 다 될 때까지 패키지 설치가 거절된다.
    /// 여기서 안 돼도 설치는 성공이다: 표식(.seonos-ready)이 없으면 처음 켤 때 seonos-keyring.service 가 만든다
    fn signing_keys(&mut self) {
        let keys = "pacman-key --init && pacman-key --populate && touch /etc/pacman.d/gnupg/.seonos-ready; done=$?; gpgconf --homedir /etc/pacman.d/gnupg --kill all; exit $done";
        if let Err(e) = self.inside(&["sh", "-c", keys]) {
            self.log(&format!("서명 키는 처음 켤 때 만든다: {e}"));
        }
    }

    // ── 되돌리기 ─────────────────────────────────────────────

    fn undo(&mut self) {
        let beside = self.plan.how == How::Free;
        if beside && !self.efi_was_there && Path::new(EFI).join("EFI/seonOS").exists() {
            let _ = fs::remove_dir_all(Path::new(EFI).join("EFI/seonOS"));
            // "Boot0003* seonOS\t..." 에서 번호
            for l in sh::read("efibootmgr", &[]).unwrap_or_default().lines().filter(|l| l.contains(" seonOS")) {
                if let Some(n) = l.strip_prefix("Boot").and_then(|l| l.get(..4)) {
                    let _ = self.sh("efibootmgr", &["-q", "-b", n, "-B"]);
                }
            }
        }
        let _ = sh::read("umount", &["-R", TARGET]).or_else(|_| sh::read("umount", &["-Rl", TARGET]));
        if beside {
            for id in std::mem::take(&mut self.made) {
                let gone = device_now(&id).and_then(|dev| {
                    let name = dev.file_name()?.to_str()?.to_owned();
                    let n = fs::read_to_string(format!("/sys/class/block/{name}/partition")).ok()?;
                    self.sh("sfdisk", &["--delete", &self.plan.disk, n.trim()]).ok()
                });
                self.log(if gone.is_some() { "만든 파티션을 지웠다" } else { "만든 파티션이 없거나 지우지 못했다" });
            }
        }
    }

    fn at(&self, path: &str) -> PathBuf {
        Path::new(TARGET).join(path)
    }

    fn read(&self, path: &str) -> Done<String> {
        fs::read_to_string(self.at(path)).map_err(|e| format!("/{path}: {e}"))
    }

    fn write(&self, path: &str, text: &str) -> Done {
        let to = self.at(path);
        to.parent().map_or(Ok(()), fs::create_dir_all).and_then(|_| fs::write(&to, text)).map_err(|e| format!("/{path}: {e}"))
    }
}

fn uuid() -> Done<String> {
    fs::read_to_string("/proc/sys/kernel/random/uuid").map(|s| s.trim().to_owned()).map_err(|e| e.to_string())
}

fn device_now(partuuid: &str) -> Option<PathBuf> {
    fs::canonicalize(format!("/dev/disk/by-partuuid/{}", partuuid.to_lowercase())).ok()
}

/// 방금 만든 파티션이 나타날 때까지
fn device(partuuid: &str) -> Done<String> {
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        let _ = sh::read("udevadm", &["settle", "--timeout=5"]);
        if let Some(d) = device_now(partuuid) {
            return Ok(d.to_string_lossy().into_owned());
        }
        if Instant::now() > until {
            return Err("만든 파티션이 나타나지 않는다".into());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// FAT 은 대소문자를 가리지 않지만 적힌 대로 보여 준다
fn find_any_case(base: &Path, path: &str) -> Option<PathBuf> {
    path.split('/').try_fold(base.to_owned(), |at, name| {
        fs::read_dir(at).ok()?.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name)).map(|e| e.path())
    })
}

#[test]
fn steps_meet() {
    let steps = [Step::Disk, Step::Files, Step::Boot, Step::Settings].map(span);
    assert_eq!((steps[0].0, steps[3].1), (0.0, 1.0));
    assert!(steps.windows(2).all(|w| w[0].1 == w[1].0));
}
