//! Reading an OpenXR `active_runtime.json`: which library is the runtime.
//! Plain text work, so it builds and is tested off the headset too.

/// The `library_path` of an `active_runtime.json` at `manifest`: as it is
/// if absolute or a bare library name, else beside the manifest.
pub(crate) fn library_path(json: &str, manifest: &str) -> Option<String> {
    let after = &json[json.find("\"library_path\"")? + "\"library_path\"".len()..];
    let after = after.trim_start().strip_prefix(':')?.trim_start();
    let body = after.strip_prefix('"')?;
    let mut path = String::new();
    let mut chars = body.chars();
    loop {
        match chars.next()? {
            '"' => break,
            '\\' => path.push(chars.next()?),
            c => path.push(c),
        }
    }
    if path.is_empty() {
        return None;
    }
    if path.starts_with('/') || !path.contains('/') {
        return Some(path);
    }
    let dir = &manifest[..manifest.rfind('/')?];
    Some(format!("{dir}/{path}"))
}

#[cfg(test)]
mod tests {
    use super::library_path;

    const AT: &str = "/vendor/etc/openxr/1/active_runtime.json";

    #[test]
    fn an_absolute_path_is_taken_as_it_is() {
        let json = r#"{ "file_format_version": "1.0.0",
            "runtime": { "name": "SteamVR", "library_path": "/data/steamvr/bin/vrclient.so" } }"#;
        assert_eq!(
            library_path(json, AT).as_deref(),
            Some("/data/steamvr/bin/vrclient.so")
        );
    }

    #[test]
    fn a_relative_path_is_beside_the_manifest_and_a_bare_name_is_the_linkers() {
        let rel = r#"{"runtime":{"library_path":"..\/lib\/libxr.so"}}"#;
        assert_eq!(
            library_path(rel, AT).as_deref(),
            Some("/vendor/etc/openxr/1/../lib/libxr.so")
        );
        let bare = r#"{"runtime":{"library_path" : "libopenxr_rt.so"}}"#;
        assert_eq!(library_path(bare, AT).as_deref(), Some("libopenxr_rt.so"));
    }

    #[test]
    fn a_manifest_without_one_names_nothing() {
        assert_eq!(library_path(r#"{"runtime":{"name":"x"}}"#, AT), None);
        assert_eq!(library_path(r#"{"runtime":{"library_path":""}}"#, AT), None);
        assert_eq!(
            library_path(r#"{"runtime":{"library_path":"/unterminated"#, AT),
            None
        );
    }
}
