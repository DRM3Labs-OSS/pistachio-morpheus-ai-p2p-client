//! FFI bindings for other languages.
//!
//! Provides C-compatible exports for embedding in Node.js, Python, etc.

use std::ffi::{CStr, CString};
use std::os::raw::c_char;

/// Chat completion via FFI.
///
/// # Safety
///
/// - `request_json` must be a valid null-terminated C string
/// - Caller must free the returned string with `morpheus_free`
#[no_mangle]
pub unsafe extern "C" fn morpheus_chat(request_json: *const c_char) -> *mut c_char {
    let request_str = match CStr::from_ptr(request_json).to_str() {
        Ok(s) => s,
        Err(_) => return std::ptr::null_mut(),
    };

    // Parse request
    let request: std::result::Result<crate::ChatRequest, _> = serde_json::from_str(request_str);
    let request = match request {
        Ok(r) => r,
        Err(e) => {
            let error = crate::Error::sdk("json_error", format!("Invalid request JSON: {}", e));
            let json = serde_json::to_string(&error).unwrap_or_default();
            return CString::new(json).unwrap().into_raw();
        }
    };

    // Create runtime and execute
    let rt = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(e) => {
            let error =
                crate::Error::sdk("runtime_error", format!("Failed to create runtime: {}", e));
            let json = serde_json::to_string(&error).unwrap_or_default();
            return CString::new(json).unwrap().into_raw();
        }
    };

    let result = rt.block_on(async {
        let client = match crate::MorpheusClient::from_env().await {
            Ok(c) => c,
            Err(e) => return Err(e),
        };
        client.chat(request, None).await
    });

    let json = match result {
        Ok(response) => serde_json::to_string(&response).unwrap_or_default(),
        Err(error) => serde_json::to_string(&error).unwrap_or_default(),
    };

    CString::new(json).unwrap().into_raw()
}

/// Free a string returned by morpheus functions.
///
/// # Safety
///
/// - `ptr` must have been returned by a morpheus function
/// - `ptr` must not be used after calling this function
#[no_mangle]
pub unsafe extern "C" fn morpheus_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        let _ = CString::from_raw(ptr);
    }
}

/// Get version string.
#[no_mangle]
pub extern "C" fn morpheus_version() -> *const c_char {
    static VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "\0");
    VERSION.as_ptr() as *const c_char
}
