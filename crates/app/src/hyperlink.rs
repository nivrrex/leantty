//! OSC 8 超链接策略与平台打开器。
//!
//! 与 Zig 版本保持一致：只允许 `http` / `https` / `mailto` / `file`，
//! 拒绝 `javascript:`、`data:` 等脚本或数据 URI，并限制长度和控制字符。

#[cfg(unix)]
use std::process::{Command, Stdio};

const MAX_URI_LEN: usize = 4096;

/// 返回 URI 是否允许交给系统打开器。
pub fn allowed(uri: &str) -> bool {
    if uri.is_empty() || uri.len() > MAX_URI_LEN {
        return false;
    }
    if uri.bytes().any(|b| b <= 0x20 || b == 0x7f) {
        return false;
    }
    let Some(colon) = uri.find(':') else {
        return false;
    };
    if colon == 0 {
        return false;
    }
    let scheme = &uri[..colon];
    ["http", "https", "mailto", "file"]
        .iter()
        .any(|s| scheme.eq_ignore_ascii_case(s))
}

/// 通过平台默认打开器打开已通过白名单的 URI。
pub fn open(uri: &str) {
    if !allowed(uri) {
        return;
    }
    #[cfg(unix)]
    {
        match Command::new("xdg-open")
            .arg(uri)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(mut child) => {
                let _ = std::thread::Builder::new()
                    .name("open-uri".to_string())
                    .spawn(move || {
                        let _ = child.wait();
                    });
            }
            Err(e) => eprintln!("open link: {}", e),
        }
    }
    #[cfg(windows)]
    {
        open_windows(uri);
    }
}

#[cfg(windows)]
fn open_windows(uri: &str) {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            hwnd: *mut c_void,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show_cmd: i32,
        ) -> *mut c_void;
    }

    let wide: Vec<u16> = uri.encode_utf16().chain(std::iter::once(0)).collect();
    let operation: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: 两个 UTF-16 字符串在调用期间有效，其余参数显式传空指针。
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            operation.as_ptr(),
            wide.as_ptr(),
            null(),
            null(),
            1,
        )
    };
    if result as isize <= 32 {
        eprintln!("open link failed: {}", uri);
    }
}

#[cfg(test)]
mod tests {
    use super::allowed;

    #[test]
    fn allowed_schemes_match_zig_policy() {
        assert!(allowed("http://example.com/a?b=1"));
        assert!(allowed("HTTPS://example.com/"));
        assert!(allowed("mailto:user@example.com"));
        assert!(allowed("file:///tmp/a.txt"));
        assert!(!allowed("javascript:alert(1)"));
        assert!(!allowed("data:text/plain,hello"));
        assert!(!allowed("ssh://host"));
        assert!(!allowed(""));
        assert!(!allowed("http://example.com/a b"));
        assert!(!allowed("http://example.com/\x1b"));
    }
}
