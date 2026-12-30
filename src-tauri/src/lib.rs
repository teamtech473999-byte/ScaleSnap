use image::ImageReader;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::Manager;

#[derive(Serialize)]
struct ConversionResult {
    input: String,
    output: String,
    width: u32,
    height: u32,
}

// Run image conversion on a dedicated blocking worker,
// keeping the Windows application interface responsive.
#[tauri::command]
async fn convert_to_png(
    input_path: String,
    output_dir: String,
) -> Result<ConversionResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        convert_to_png_blocking(input_path, output_dir)
    })
    .await
    .map_err(|error| format!("Image worker failed: {error}"))?
}

// Actual image processing runs outside the UI thread.
fn convert_to_png_blocking(
    input_path: String,
    output_dir: String,
) -> Result<ConversionResult, String> {
    let input = PathBuf::from(&input_path);
    let output_folder = PathBuf::from(&output_dir);

    if !input.is_file() {
        return Err("The selected input file does not exist.".into());
    }

    if !output_folder.is_dir() {
        return Err("Choose an existing output folder.".into());
    }

    let decoded = ImageReader::open(&input)
        .map_err(|e| format!("Could not open image: {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("Could not identify image format: {e}"))?
        .decode()
        .map_err(|e| format!("Image decoding failed: {e}"))?;

    let width = decoded.width();
    let height = decoded.height();

    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| "Invalid input filename.".to_string())?;

    // Never overwrite an existing output file.
    let mut output = output_folder.join(format!("{stem}.png"));
    let mut suffix = 1_u32;

    while output.exists() {
        output = output_folder.join(format!("{stem}_{suffix}.png"));
        suffix += 1;
    }

    let temp = temporary_path(&output);

    decoded
        .save_with_format(&temp, image::ImageFormat::Png)
        .map_err(|e| {
            let _ = std::fs::remove_file(&temp);
            format!("PNG encoding failed: {e}")
        })?;

    if let Err(error) = std::fs::rename(&temp, &output) {
        let _ = std::fs::remove_file(&temp);
        return Err(format!("Could not save output file: {error}"));
    }

    Ok(ConversionResult {
        input: input_path,
        output: output.to_string_lossy().into_owned(),
        width,
        height,
    })
}

fn temporary_path(output: &Path) -> PathBuf {
    let filename = output
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("image.png");

    output.with_file_name(format!(".{filename}.snapscale-tmp"))
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![convert_to_png])
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title("SnapScale");
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running SnapScale");
}
