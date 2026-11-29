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
        let trimmed = url.trim();
        if !trimmed.starts_with("https://") {
            return Err("仅支持 https:// 开头的素材链接".into());
        }
        unsafe {
            let nsurl = NSURL::URLWithString(&NSString::from_str(trimmed))
                .ok_or_else(|| "素材链接格式无效".to_string())?;
            let config = NSURLSessionConfiguration::ephemeralSessionConfiguration();
            if let Some(proxy) = Retained::from_raw(CFNetworkCopySystemProxySettings()) {
                config.setConnectionProxyDictionary(Some(&proxy));
            }
            config.setTimeoutIntervalForRequest(15.0);
            config.setTimeoutIntervalForResource(30.0);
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
            let task = session.downloadTaskWithURL_completionHandler(&nsurl, &completion);
            task.resume();
            let res = rx
                .recv_timeout(Duration::from_secs(32))
                .map_err(|_| "下载超时，请检查网络连接".to_string())?;
            session.finishTasksAndInvalidate();
            res
        }
    }
}

#[cfg(target_os = "macos")]
pub use mac::download_https;
