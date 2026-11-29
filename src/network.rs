//! Native HTTPS downloads via NSURLSession inheriting macOS system proxy settings.
#[cfg(target_os = "macos")]
mod mac {
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2_foundation::*;
    use std::{io::Read, sync::mpsc, time::Duration};

    #[link(name = "CFNetwork", kind = "framework")]
    extern "C" {
        fn CFNetworkCopySystemProxySettings() -> *mut NSDictionary;
    }

    pub fn download_https(url: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
        download_https_with_headers(url, max_bytes, &[])
    }

    pub fn download_https_with_headers(
        url: &str,
        max_bytes: usize,
        headers: &[(&str, &str)],
    ) -> Result<Vec<u8>, String> {
        let trimmed = url.trim();
        if !trimmed.starts_with("https://") {
            return Err("仅支持 https:// 开头的素材链接".into());
        }
        unsafe {
            let nsurl = NSURL::URLWithString(&NSString::from_str(trimmed))
                .ok_or_else(|| "素材链接格式无效".to_string())?;
            let request = NSMutableURLRequest::requestWithURL(&nsurl);
            let default_ua = format!("OpenClack/{} (macOS)", env!("CARGO_PKG_VERSION"));
            request.setValue_forHTTPHeaderField(
                Some(&NSString::from_str(&default_ua)),
                &NSString::from_str("User-Agent"),
            );
            for (name, value) in headers {
                request.setValue_forHTTPHeaderField(
                    Some(&NSString::from_str(value)),
                    &NSString::from_str(name),
                );
            }
            let config = NSURLSessionConfiguration::ephemeralSessionConfiguration();
            if let Some(proxy) = Retained::from_raw(CFNetworkCopySystemProxySettings()) {
                config.setConnectionProxyDictionary(Some(&proxy));
            }
            config.setTimeoutIntervalForRequest(20.0);
            config.setTimeoutIntervalForResource(90.0);
            let session = NSURLSession::sessionWithConfiguration(&config);
            let (tx, rx) = mpsc::channel();
            let completion = RcBlock::new(
                move |location: *mut NSURL, response: *mut NSURLResponse, error: *mut NSError| {
                    let result = objc2::rc::autoreleasepool(|_| -> Result<Vec<u8>, String> {
                        if let Some(err) = error.as_ref() {
                            return Err(format!("下载失败：{}", err.localizedDescription()));
                        }
                        if let Some(resp) = response.as_ref() {
                            if let Some(http) = resp.downcast_ref::<NSHTTPURLResponse>() {
                                let code = http.statusCode();
                                if !(200..300).contains(&code) {
                                    return Err(format!("下载失败：HTTP {code}"));
                                }
                            }
                        }
                        let loc = location
                            .as_ref()
                            .and_then(|u| u.path())
                            .ok_or_else(|| "未收到下载文件".to_string())?;
                        let mut file = std::fs::File::open(loc.to_string())
                            .map_err(|e| format!("读取临时文件失败：{e}"))?;
                        let mut buf = Vec::new();
                        file.by_ref()
                            .take((max_bytes + 1) as u64)
                            .read_to_end(&mut buf)
                            .map_err(|e| format!("读取下载内容失败：{e}"))?;
                        if buf.len() > max_bytes {
                            return Err(format!(
                                "文件超过大小限制（最大 {} MiB）",
                                max_bytes / (1024 * 1024)
                            ));
                        }
                        Ok(buf)
                    });
                    let _ = tx.send(result);
                },
            );
            let task = session.downloadTaskWithRequest_completionHandler(&request, &completion);
            task.resume();
            let res = rx
                .recv_timeout(Duration::from_secs(92))
                .map_err(|_| "下载超时，请检查网络连接".to_string())?;
            session.finishTasksAndInvalidate();
            res
        }
    }
}

#[cfg(target_os = "macos")]
pub use mac::{download_https, download_https_with_headers};

#[cfg(target_os = "windows")]
mod win {
    use windows::{
        core::PCWSTR,
        Win32::{
            Foundation::{GlobalFree, HGLOBAL},
            Networking::WinHttp::{
                WinHttpCloseHandle, WinHttpConnect, WinHttpCrackUrl,
                WinHttpGetIEProxyConfigForCurrentUser, WinHttpOpen, WinHttpOpenRequest,
                WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData,
                WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
                URL_COMPONENTS, WINHTTP_ACCESS_TYPE, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                WINHTTP_ACCESS_TYPE_NAMED_PROXY, WINHTTP_ACCESS_TYPE_NO_PROXY,
                WINHTTP_CURRENT_USER_IE_PROXY_CONFIG, WINHTTP_FLAG_SECURE,
                WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3,
                WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_QUERY_FLAG_NUMBER,
                WINHTTP_QUERY_STATUS_CODE,
            },
        },
    };

    struct WinHttpHandle(*mut core::ffi::c_void);
    impl Drop for WinHttpHandle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Detect manual system proxy (e.g. Clash / v2rayN / Windows Internet Settings or HTTPS_PROXY env)
    /// so WinHTTP connects immediately without hanging on WPAD auto-detection.
    unsafe fn detect_system_proxy() -> Option<(String, Option<String>)> {
        let mut cfg = WINHTTP_CURRENT_USER_IE_PROXY_CONFIG::default();
        if WinHttpGetIEProxyConfigForCurrentUser(&mut cfg).is_ok() {
            let proxy = if !cfg.lpszProxy.is_null() {
                let s = cfg.lpszProxy.to_string().unwrap_or_default();
                let _ = GlobalFree(HGLOBAL(cfg.lpszProxy.0 as *mut _));
                Some(s)
            } else {
                None
            };
            let bypass = if !cfg.lpszProxyBypass.is_null() {
                let s = cfg.lpszProxyBypass.to_string().unwrap_or_default();
                let _ = GlobalFree(HGLOBAL(cfg.lpszProxyBypass.0 as *mut _));
                Some(s)
            } else {
                None
            };
            if !cfg.lpszAutoConfigUrl.is_null() {
                let _ = GlobalFree(HGLOBAL(cfg.lpszAutoConfigUrl.0 as *mut _));
            }
            if let Some(p) = proxy.filter(|s| !s.trim().is_empty()) {
                return Some((p, bypass.filter(|s| !s.trim().is_empty())));
            }
        }
        for key in [
            "HTTPS_PROXY",
            "https_proxy",
            "HTTP_PROXY",
            "http_proxy",
            "ALL_PROXY",
        ] {
            if let Ok(val) = std::env::var(key) {
                let cleaned = val
                    .trim()
                    .trim_start_matches("https://")
                    .trim_start_matches("http://")
                    .trim_end_matches('/')
                    .to_string();
                if !cleaned.is_empty() {
                    return Some((cleaned, None));
                }
            }
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn attempt_download(
        host: &str,
        port: u16,
        full_path: &str,
        max_bytes: usize,
        headers: &[(&str, &str)],
        access_type: WINHTTP_ACCESS_TYPE,
        proxy: Option<&str>,
        bypass: Option<&str>,
    ) -> Result<Vec<u8>, String> {
        let ua = to_wide(&format!(
            "OpenClack/{} (Windows)",
            env!("CARGO_PKG_VERSION")
        ));
        let proxy_w = proxy.map(to_wide);
        let bypass_w = bypass.map(to_wide);
        let session = WinHttpHandle(WinHttpOpen(
            PCWSTR(ua.as_ptr()),
            access_type,
            proxy_w
                .as_ref()
                .map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr())),
            bypass_w
                .as_ref()
                .map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr())),
            0,
        ));
        if session.0.is_null() {
            return Err("初始化 WinHTTP 失败".into());
        }
        let _ = WinHttpSetTimeouts(session.0, 12_000, 12_000, 20_000, 90_000);
        let tls_flags: u32 =
            WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3;
        let _ = WinHttpSetOption(
            Some(session.0),
            WINHTTP_OPTION_SECURE_PROTOCOLS,
            Some(std::slice::from_raw_parts(
                &tls_flags as *const u32 as *const u8,
                std::mem::size_of::<u32>(),
            )),
        );

        let wide_host = to_wide(host);
        let connect = WinHttpHandle(WinHttpConnect(
            session.0,
            PCWSTR(wide_host.as_ptr()),
            port,
            0,
        ));
        if connect.0.is_null() {
            return Err("连接服务器失败，请检查网络或代理设置".into());
        }

        let verb = to_wide("GET");
        let wide_path = to_wide(full_path);
        let request = WinHttpHandle(WinHttpOpenRequest(
            connect.0,
            PCWSTR(verb.as_ptr()),
            PCWSTR(wide_path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ));
        if request.0.is_null() {
            return Err("创建 HTTPS 请求失败".into());
        }

        let header_block = if headers.is_empty() {
            None
        } else {
            let mut joined = String::new();
            for (k, v) in headers {
                joined.push_str(k);
                joined.push_str(": ");
                joined.push_str(v);
                joined.push_str("\r\n");
            }
            Some(joined.encode_utf16().collect::<Vec<u16>>())
        };
        WinHttpSendRequest(request.0, header_block.as_deref(), None, 0, 0, 0)
            .map_err(|e| format!("发送请求失败：{e}"))?;

        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|e| format!("接收响应失败：{e}"))?;

        let mut status_code: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status_code as *mut u32 as *mut core::ffi::c_void),
            &mut status_len,
            std::ptr::null_mut(),
        );
        if !(200..300).contains(&status_code) {
            return Err(format!("下载失败：HTTP {status_code}"));
        }

        let mut out = Vec::new();
        loop {
            let mut avail: u32 = 0;
            WinHttpQueryDataAvailable(request.0, &mut avail)
                .map_err(|e| format!("读取数据长度失败：{e}"))?;
            if avail == 0 {
                break;
            }
            let to_read = (avail as usize).min(64 * 1024);
            let mut chunk = vec![0u8; to_read];
            let mut read: u32 = 0;
            WinHttpReadData(
                request.0,
                chunk.as_mut_ptr() as *mut core::ffi::c_void,
                to_read as u32,
                &mut read,
            )
            .map_err(|e| format!("读取下载内容失败：{e}"))?;
            if read == 0 {
                break;
            }
            if out.len() + read as usize > max_bytes {
                return Err(format!(
                    "文件超过大小限制（最大 {} MiB）",
                    max_bytes / (1024 * 1024)
                ));
            }
            out.extend_from_slice(&chunk[..read as usize]);
        }
        Ok(out)
    }

    pub fn download_https(url: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
        download_https_with_headers(url, max_bytes, &[])
    }

    pub fn download_https_with_headers(
        url: &str,
        max_bytes: usize,
        headers: &[(&str, &str)],
    ) -> Result<Vec<u8>, String> {
        let trimmed = url.trim();
        if !trimmed.starts_with("https://") {
            return Err("仅支持 https:// 开头的素材链接".into());
        }
        let wide_url = to_wide(trimmed);

        let mut host_buf = vec![0u16; 512];
        let mut path_buf = vec![0u16; 2048];
        let mut extra_buf = vec![0u16; 1024];
        let mut comps = URL_COMPONENTS {
            dwStructSize: std::mem::size_of::<URL_COMPONENTS>() as u32,
            lpszHostName: windows::core::PWSTR(host_buf.as_mut_ptr()),
            dwHostNameLength: host_buf.len() as u32,
            lpszUrlPath: windows::core::PWSTR(path_buf.as_mut_ptr()),
            dwUrlPathLength: path_buf.len() as u32,
            lpszExtraInfo: windows::core::PWSTR(extra_buf.as_mut_ptr()),
            dwExtraInfoLength: extra_buf.len() as u32,
            ..Default::default()
        };

        unsafe {
            WinHttpCrackUrl(&wide_url[..wide_url.len() - 1], 0, &mut comps)
                .map_err(|_| "素材链接格式无效".to_string())?;

            let host = String::from_utf16_lossy(&host_buf[..comps.dwHostNameLength as usize]);
            let mut full_path =
                String::from_utf16_lossy(&path_buf[..comps.dwUrlPathLength as usize]);
            if comps.dwExtraInfoLength > 0 {
                full_path.push_str(&String::from_utf16_lossy(
                    &extra_buf[..comps.dwExtraInfoLength as usize],
                ));
            }
            if full_path.is_empty() {
                full_path.push('/');
            }
            let port = if comps.nPort == 0 { 443 } else { comps.nPort };

            // 1. Prefer explicit system proxy (Clash/v2rayN/Windows Internet Settings) to avoid WPAD stalls.
            if let Some((proxy, bypass)) = detect_system_proxy() {
                if let Ok(bytes) = attempt_download(
                    &host,
                    port,
                    &full_path,
                    max_bytes,
                    headers,
                    WINHTTP_ACCESS_TYPE_NAMED_PROXY,
                    Some(&proxy),
                    bypass.as_deref(),
                ) {
                    return Ok(bytes);
                }
            }
            // 2. Try automatic proxy (PAC / WinHTTP auto-config).
            if let Ok(bytes) = attempt_download(
                &host,
                port,
                &full_path,
                max_bytes,
                headers,
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                None,
                None,
            ) {
                return Ok(bytes);
            }
            // 3. Final direct fallback (no proxy).
            attempt_download(
                &host,
                port,
                &full_path,
                max_bytes,
                headers,
                WINHTTP_ACCESS_TYPE_NO_PROXY,
                None,
                None,
            )
        }
    }
}

#[cfg(target_os = "windows")]
pub use win::{download_https, download_https_with_headers};
