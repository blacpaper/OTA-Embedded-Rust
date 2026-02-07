use bsdiff::diff;

/// 生成差分包
pub fn generate_patch(old_path: &str, new_path: &str, patch_path: &str) -> Result<(usize, usize), String> {
    let old_data = std::fs::read(old_path).map_err(|e| e.to_string())?;
    let new_data = std::fs::read(new_path).map_err(|e| e.to_string())?;

    let mut patch_data = Vec::new();
    diff(&old_data, &new_data, &mut patch_data).map_err(|e| e.to_string())?;

    std::fs::write(patch_path, &patch_data).map_err(|e| e.to_string())?;

    Ok((old_data.len(), patch_data.len()))
}

/// 获取差分包路径
pub fn get_patch_path(from_version: &str, to_version: &str) -> String {
    format!("patches/{}-{}.patch", from_version, to_version)
}