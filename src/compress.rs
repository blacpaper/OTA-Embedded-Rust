use async_compression::tokio::write::GzipEncoder;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use sha2::{Sha256, Digest};

pub async fn compress_firmware(input_path: &str, output_path: &str) -> (usize, usize, String) {
    // 读取原始文件
    let mut input = File::open(input_path).await.unwrap();
    let mut original_data = Vec::new();
    input.read_to_end(&mut original_data).await.unwrap();
    let original_size = original_data.len();

    // 计算 SHA256
    let mut hasher = Sha256::new();
    hasher.update(&original_data);
    let checksum = format!("{:x}", hasher.finalize());

    // gzip 压缩
    let mut encoder = GzipEncoder::new(Vec::new());
    encoder.write_all(&original_data).await.unwrap();
    encoder.shutdown().await.unwrap();
    let compressed_data = encoder.into_inner();
    let compressed_size = compressed_data.len();

    // 写入压缩文件
    let mut output = File::create(output_path).await.unwrap();
    output.write_all(&compressed_data).await.unwrap();

    println!("压缩: {}KB → {}KB ({:.1}%)",
             original_size / 1024,
             compressed_size / 1024,
             (compressed_size as f64 / original_size as f64) * 100.0
    );


    (original_size, compressed_size, checksum)
}

pub fn get_compressed_path(original: &str) -> String {
    format!("{}.gz", original)
}