use std::env;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

fn append_dir_files(builder: &mut tar::Builder<std::fs::File>, base: &Path, dir: &Path) -> anyhow::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            append_dir_files(builder, base, &path)?;
        } else if file_type.is_file() {
            let rel = path.strip_prefix(base).expect("strip_prefix failed");
            builder.append_path_with_name(&path, rel)?;
        }
    }
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let out_dir = PathBuf::from(env::var("OUT_DIR")?);

    let data_json_path = manifest_dir.join("node_modules/linux-command/dist/data.json");
    let command_dir = manifest_dir.join("node_modules/linux-command/command");

    println!("cargo:rerun-if-changed={}", data_json_path.display());
    println!("cargo:rerun-if-changed={}", command_dir.display());

    // 1) data.json => zstd
    let mut data_bytes = Vec::new();
    fs::File::open(&data_json_path)?.read_to_end(&mut data_bytes)?;

    let data_out = out_dir.join("embedded-data.json.zst");
    let data_out_file = fs::File::create(&data_out)?;
    // 使用更高压缩级别：更小的嵌入体积（以更慢的构建为代价）
    let mut encoder = zstd::stream::write::Encoder::new(data_out_file, 19)?;
    encoder.write_all(&data_bytes)?;
    encoder.finish()?;

    // 2) command/*.md => tar => zstd
    let tar_out = out_dir.join("embedded-commands.tar");
    {
        let tar_file = fs::File::create(&tar_out)?;
        let mut builder = tar::Builder::new(tar_file);
        append_dir_files(&mut builder, &command_dir, &command_dir)?;
        builder.finish()?;
    }

    let commands_out = out_dir.join("embedded-commands.tar.zst");
    let commands_out_file = fs::File::create(&commands_out)?;
    let mut encoder = zstd::stream::write::Encoder::new(commands_out_file, 19)?;

    let mut reader = fs::File::open(&tar_out)?;
    std::io::copy(&mut reader, &mut encoder)?;
    encoder.finish()?;

    Ok(())
}

