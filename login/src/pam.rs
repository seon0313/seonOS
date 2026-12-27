//! 비밀번호 확인은 시스템의 PAM 에 맡긴다. 여기서는 비밀번호를 맞춰 보지도, 저장하지도 않는다.
//!
//! libpam 은 실행할 때 연다 → 빌드에 개발용 패키지가 필요 없고, 없는 컴퓨터에서도 나머지는 돌아간다.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::sync::OnceLock;

use crate::{secret::wipe, Refused, Secret};

#[repr(C)]
struct Message {
    style: c_int,
    text: *const c_char,
}

#[repr(C)]
struct Response {
    text: *mut c_char,
    code: c_int,
}

type Ask = extern "C" fn(c_int, *mut *const Message, *mut *mut Response, *mut c_void) -> c_int;

#[repr(C)]
struct Conversation {
    ask: Ask,
    data: *mut c_void,
}

type Handle = *mut c_void;

struct Api {
    start: unsafe extern "C" fn(*const c_char, *const c_char, *const Conversation, *mut Handle) -> c_int,
    end: unsafe extern "C" fn(Handle, c_int) -> c_int,
    authenticate: unsafe extern "C" fn(Handle, c_int) -> c_int,
    acct_mgmt: unsafe extern "C" fn(Handle, c_int) -> c_int,
    setcred: unsafe extern "C" fn(Handle, c_int) -> c_int,
    open_session: unsafe extern "C" fn(Handle, c_int) -> c_int,
    close_session: unsafe extern "C" fn(Handle, c_int) -> c_int,
    set_item: unsafe extern "C" fn(Handle, c_int, *const c_void) -> c_int,
    putenv: unsafe extern "C" fn(Handle, *const c_char) -> c_int,
    getenvlist: unsafe extern "C" fn(Handle) -> *mut *mut c_char,
}

const SUCCESS: c_int = 0;
const PERM_DENIED: c_int = 6;
const AUTH_ERR: c_int = 7;
const USER_UNKNOWN: c_int = 10;
const MAXTRIES: c_int = 11;
const NEW_AUTHTOK_REQD: c_int = 12;
const ACCT_EXPIRED: c_int = 13;
const CONV_ERR: c_int = 19;
const PROMPT_ECHO_OFF: c_int = 1;
const PROMPT_ECHO_ON: c_int = 2;
const ITEM_TTY: c_int = 3;
const ESTABLISH_CRED: c_int = 2;
const DELETE_CRED: c_int = 4;

#[allow(clippy::missing_transmute_annotations)] // 받는 쪽(Api)에 모양이 적혀 있다
fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        // PAM 모듈들도 같은 libpam 을 쓰므로 모두에게 보이게 연다
        let lib = libc::dlopen(c"libpam.so.0".as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL);
        if lib.is_null() {
            return None;
        }
        // Safety: Linux-PAM 의 이름과 모양은 바뀌지 않는다
        macro_rules! get {
            ($name:literal) => {{
                let f = libc::dlsym(lib, $name.as_ptr());
                if f.is_null() {
                    return None;
                }
                std::mem::transmute::<*mut c_void, _>(f)
            }};
        }
        Some(Api {
            start: get!(c"pam_start"),
            end: get!(c"pam_end"),
            authenticate: get!(c"pam_authenticate"),
            acct_mgmt: get!(c"pam_acct_mgmt"),
            setcred: get!(c"pam_setcred"),
            open_session: get!(c"pam_open_session"),
            close_session: get!(c"pam_close_session"),
            set_item: get!(c"pam_set_item"),
            putenv: get!(c"pam_putenv"),
            getenvlist: get!(c"pam_getenvlist"),
        })
    })
    .as_ref()
}

/// PAM 이 물으면 대답할 것
struct Answers {
    user: CString,
    password: Secret,
    /// 비밀번호는 한 번만 대답한다. 또 물으면(일회용 번호 등) 우리가 모르는 것이다
    asked: bool,
}

extern "C" fn ask(n: c_int, messages: *mut *const Message, out: *mut *mut Response, data: *mut c_void) -> c_int {
    if n <= 0 || messages.is_null() || out.is_null() || data.is_null() {
        return CONV_ERR;
    }
    let n = n as usize;
    // Safety: PAM 이 약속한 모양. 대답은 PAM 이 free 하므로 calloc/strdup 으로 만든다
    unsafe {
        let answers = &mut *(data as *mut Answers);
        let replies = libc::calloc(n, std::mem::size_of::<Response>()) as *mut Response;
        if replies.is_null() {
            return CONV_ERR;
        }
        for i in 0..n {
            let message = &**messages.add(i);
            let text = match message.style {
                PROMPT_ECHO_OFF if !answers.asked => {
                    answers.asked = true;
                    let bytes = answers.password.reveal().as_bytes();
                    let copy = libc::calloc(bytes.len() + 1, 1) as *mut c_char;
                    if !copy.is_null() {
                        std::ptr::copy_nonoverlapping(bytes.as_ptr(), copy.cast(), bytes.len());
                    }
                    copy
                }
                PROMPT_ECHO_ON => libc::strdup(answers.user.as_ptr()),
                PROMPT_ECHO_OFF => std::ptr::null_mut(),
                // 알림 (대답이 필요 없다)
                _ => continue,
            };
            if text.is_null() {
                for r in 0..i {
                    let t = (*replies.add(r)).text;
                    if !t.is_null() {
                        wipe(std::slice::from_raw_parts_mut(t.cast(), libc::strlen(t)));
                        libc::free(t.cast());
                    }
                }
                libc::free(replies.cast());
                return CONV_ERR;
            }
            (*replies.add(i)).text = text;
        }
        *out = replies;
    }
    SUCCESS
}

fn refused(code: c_int) -> Refused {
    match code {
        AUTH_ERR | USER_UNKNOWN => Refused::Wrong,
        MAXTRIES => Refused::TooMany,
        NEW_AUTHTOK_REQD | ACCT_EXPIRED => Refused::Expired,
        PERM_DENIED => Refused::Denied,
        _ => Refused::Broken,
    }
}

/// 한 사람의 로그인 한 번
pub struct Login {
    api: &'static Api,
    handle: Handle,
    /// PAM 이 이 주소를 들고 있다
    answers: *mut Answers,
    last: c_int,
    opened: bool,
}

impl Login {
    /// `service` = /etc/pam.d 의 이름
    pub fn new(service: &str, user: &str, password: Secret) -> Result<Self, Refused> {
        let api = api().ok_or(Refused::Broken)?;
        let (service, user) = (CString::new(service).map_err(|_| Refused::Broken)?, CString::new(user).map_err(|_| Refused::Wrong)?);
        // 비밀번호 안의 0 은 PAM 에 넘길 수 없다
        if password.reveal().contains('\0') {
            return Err(Refused::Wrong);
        }
        let answers = Box::into_raw(Box::new(Answers { user, password, asked: false }));
        let mut handle: Handle = std::ptr::null_mut();
        let conversation = Conversation { ask, data: answers.cast() };
        // Safety: start 는 conversation 을 복사해 간다. answers 는 drop 까지 살아 있다
        let last = unsafe { (api.start)(service.as_ptr(), (*answers).user.as_ptr(), &conversation, &mut handle) };
        let login = Self { api, handle, answers, last, opened: false };
        if last == SUCCESS { Ok(login) } else { Err(Refused::Broken) }
    }

    fn step(&mut self, code: c_int) -> Result<(), Refused> {
        self.last = code;
        if code == SUCCESS { Ok(()) } else { Err(refused(code)) }
    }

    /// 비밀번호가 맞고, 이 계정을 쓸 수 있나
    pub fn check(&mut self) -> Result<(), Refused> {
        let code = unsafe { (self.api.authenticate)(self.handle, 0) };
        // 확인이 끝났으니 바로 지운다
        unsafe { (*self.answers).password = Secret::default() };
        self.step(code)?;
        let code = unsafe { (self.api.acct_mgmt)(self.handle, 0) };
        self.step(code)
    }

    pub fn set_tty(&mut self, tty: &str) {
        let tty = CString::new(tty).unwrap_or_default();
        unsafe { (self.api.set_item)(self.handle, ITEM_TTY, tty.as_ptr().cast()) };
    }

    pub fn set_env(&mut self, name: &str, value: &str) {
        let pair = CString::new(format!("{name}={value}")).unwrap_or_default();
        unsafe { (self.api.putenv)(self.handle, pair.as_ptr()) };
    }

    /// 세션 열기 (logind 등록, 키링 등은 PAM 모듈이 한다). 루트만
    pub fn open(&mut self) -> Result<(), Refused> {
        let code = unsafe { (self.api.setcred)(self.handle, ESTABLISH_CRED) };
        self.step(code).map_err(|_| Refused::Session)?;
        let code = unsafe { (self.api.open_session)(self.handle, 0) };
        self.opened = code == SUCCESS;
        self.step(code).map_err(|_| Refused::Session)
    }

    /// PAM 모듈들이 정한 환경 변수 (XDG_RUNTIME_DIR 등)
    pub fn env(&self) -> Vec<(String, String)> {
        let mut found = vec![];
        // Safety: 0 으로 끝나는 목록. 목록과 글자 모두 우리가 free 한다
        unsafe {
            let list = (self.api.getenvlist)(self.handle);
            if list.is_null() {
                return found;
            }
            for i in 0.. {
                let item = *list.add(i);
                if item.is_null() {
                    break;
                }
                if let Some((k, v)) = CStr::from_ptr(item).to_string_lossy().split_once('=') {
                    found.push((k.into(), v.into()));
                }
                libc::free(item.cast());
            }
            libc::free(list.cast());
        }
        found
    }
}

impl Drop for Login {
    fn drop(&mut self) {
        unsafe {
            if !self.handle.is_null() {
                if self.opened {
                    (self.api.close_session)(self.handle, 0);
                    (self.api.setcred)(self.handle, DELETE_CRED);
                }
                (self.api.end)(self.handle, self.last);
            }
            drop(Box::from_raw(self.answers));
        }
    }
}

/// 서비스가 쓰는 PAM 설정의 이름 (files/pam.d)
pub const SERVICE: &str = "seon-login";
pub const GREETER: &str = "seon-login-greeter";
/// 설치 USB 에만 있다 (iso/pkgbuild/seonos-live)
pub const LIVE: &str = "seon-login-live";

/// 루트가 아닌 프로그램이 자기 주인의 비밀번호만 확인한다 (창 모드). 로그인 설정이 없는 컴퓨터에서도 되게 배포판의 공용 설정을 쓴다
pub fn check_mine(user: &str, password: Secret) -> Result<(), Refused> {
    let dir = |name: &&str| ["/etc/pam.d", "/usr/lib/pam.d"].iter().any(|d| std::path::Path::new(d).join(name).exists());
    // Fedora, Arch, Debian·Ubuntu
    let service = ["password-auth", "system-auth", "common-auth"].into_iter().find(dir).ok_or(Refused::Broken)?;
    let mut login = Login::new(service, user, password)?;
    let code = unsafe { (login.api.authenticate)(login.handle, 0) };
    login.step(code)
}
