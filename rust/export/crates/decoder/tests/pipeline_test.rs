use ner_decoder::{find_ffmpeg, AssetStore, FrameProvider, ImageProvider, VideoProvider};
use std::path::PathBuf;
use std::sync::OnceLock;

fn test_image_path() -> PathBuf {
    // Generated once per process: two tests calling this concurrently would
    // both write `test.png` and a Windows sharing violation would fail one of
    // them nondeterministically under parallel test execution.
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(|| {
        let dir = std::env::temp_dir().join("ner_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.png");

        // Generate a 64x64 red image
        let img = image::RgbaImage::from_fn(64, 64, |x, y| {
            if x < 32 && y < 32 {
                image::Rgba([255, 0, 0, 255]) // Red top-left
            } else if x >= 32 && y < 32 {
                image::Rgba([0, 255, 0, 255]) // Green top-right
            } else if x < 32 && y >= 32 {
                image::Rgba([0, 0, 255, 255]) // Blue bottom-left
            } else {
                image::Rgba([255, 255, 0, 255]) // Yellow bottom-right
            }
        });
        img.save(&path).unwrap();
        path
    })
    .clone()
}

fn test_video_path() -> PathBuf {
    // Generated once per process for the same reason as `test_image_path`:
    // a concurrent `ffmpeg -y` rewrite would corrupt the file another test
    // is already decoding.
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(|| {
        let dir = std::env::temp_dir().join("ner_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.mp4");

        // Generate a 2-second 32x32 red video using ffmpeg
        let ffmpeg = find_ffmpeg().expect("ffmpeg not found for test video generation");
        let status = std::process::Command::new(&ffmpeg)
            .arg("-y")
            .arg("-f")
            .arg("lavfi")
            .arg("-i")
            .arg("color=c=red:s=32x32:d=2:r=30")
            .arg("-c:v")
            .arg("libx264")
            .arg("-pix_fmt")
            .arg("yuv420p")
            .arg(path.to_str().unwrap())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();

        match status {
            Ok(s) if s.success() => path,
            _ => {
                // ffmpeg not available or failed — skip video tests
                panic!("ffmpeg not available for test video generation");
            }
        }
    })
    .clone()
}

#[test]
fn test_image_provider_decodes_frame() {
    let path = test_image_path();
    let provider = ImageProvider::open(&path).expect("Failed to open image");

    let (w, h) = provider.dimensions();
    assert_eq!(w, 64);
    assert_eq!(h, 64);

    let frame = provider.get_frame(0.0).expect("Failed to get frame");
    assert_eq!(frame.width, 64);
    assert_eq!(frame.height, 64);
    assert_eq!(frame.data.len(), 64 * 64 * 4);

    // Verify top-left pixel is red
    let idx = 0;
    assert_eq!(frame.data[idx], 255); // R
    assert_eq!(frame.data[idx + 1], 0); // G
    assert_eq!(frame.data[idx + 2], 0); // B
    assert_eq!(frame.data[idx + 3], 255); // A

    // Verify bottom-right pixel is yellow
    let idx = (63 * 64 + 63) * 4;
    assert_eq!(frame.data[idx], 255); // R
    assert_eq!(frame.data[idx + 1], 255); // G
    assert_eq!(frame.data[idx + 2], 0); // B
    assert_eq!(frame.data[idx + 3], 255); // A

    println!("PASS: ImageProvider decoded 64x64 image correctly");
}

#[test]
fn test_image_provider_same_frame_for_any_time() {
    let path = test_image_path();
    let provider = ImageProvider::open(&path).expect("Failed to open image");

    let f1 = provider.get_frame(0.0).unwrap();
    let f2 = provider.get_frame(5000.0).unwrap();
    let f3 = provider.get_frame(99999.0).unwrap();

    assert_eq!(f1.data, f2.data);
    assert_eq!(f2.data, f3.data);

    println!("PASS: ImageProvider returns same frame for any timestamp");
}

#[test]
fn test_video_provider_decodes_frame() {
    let path = test_video_path();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let provider = rt.block_on(async {
        VideoProvider::open(&path)
            .await
            .expect("Failed to open video")
    });

    let (w, h) = provider.dimensions();
    assert_eq!(w, 32);
    assert_eq!(h, 32);

    assert!(provider.duration_ms() > 0.0);
    assert!(provider.fps() > 0.0);

    let frame = {
        let _guard = rt.enter();
        tokio::task::block_in_place(|| {
            provider
                .get_frame(0.0)
                .expect("Failed to decode frame at 0ms")
        })
    };
    assert_eq!(frame.width, 32);
    assert_eq!(frame.height, 32);
    assert_eq!(frame.data.len(), 32 * 32 * 4);

    // Frame should not be all black (red video)
    let non_zero = frame.data.iter().filter(|&&b| b > 0).count();
    assert!(
        non_zero > 100,
        "Frame appears mostly black, got {} non-zero bytes",
        non_zero
    );

    println!("PASS: VideoProvider decoded 32x32 frame via ffmpeg CLI");
    println!(
        "  duration_ms={:.1}, fps={:.1}",
        provider.duration_ms(),
        provider.fps()
    );
}

#[test]
fn test_asset_store_resolves_runtime_uri() {
    let dir = std::env::temp_dir().join("ner_test");
    std::fs::create_dir_all(&dir).unwrap();

    // Copy test image to assets_dir with hash filename
    let src_path = test_image_path();
    let hash = "deadbeef12345678";
    let asset_path = dir.join(hash);
    std::fs::copy(&src_path, &asset_path).unwrap();

    let store = AssetStore::new(dir.clone());

    // Test runtime:// URI resolution
    let runtime_id = format!("runtime://sha256:{}", hash);
    let resolved = store.resolve_path(&runtime_id);
    assert!(resolved.is_some(), "Failed to resolve {}", runtime_id);
    assert_eq!(resolved.unwrap(), asset_path);

    // Test has_asset
    assert!(store.has_asset(&runtime_id));

    // Test non-existent asset
    assert!(!store.has_asset("runtime://sha256:nonexistent"));

    // Test literal path resolution
    let literal_path = store.resolve_path(src_path.to_str().unwrap());
    assert!(literal_path.is_some());

    println!("PASS: AssetStore resolves runtime://sha256: URIs to real files");
}

#[tokio::test]
async fn test_asset_store_creates_providers() {
    let dir = std::env::temp_dir().join("ner_test_providers");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // Copy test image with .png extension
    // resolve_path tries common extensions when bare file not found
    let src_path = test_image_path();
    let hash = "aabbccdd11223344";
    let asset_path = dir.join(format!("{}.png", hash));
    std::fs::copy(&src_path, &asset_path).unwrap();

    let mut store = AssetStore::new(dir);
    let runtime_id = format!("runtime://sha256:{}", hash);

    let provider = store
        .get_provider(&runtime_id)
        .await
        .expect("Failed to get provider");
    let (w, h) = provider.dimensions();
    assert_eq!(w, 64);
    assert_eq!(h, 64);

    let frame = provider
        .get_frame(0.0)
        .expect("Failed to get frame from provider");
    assert_eq!(frame.width, 64);

    println!("PASS: AssetStore creates ImageProvider from runtime:// URI");
}
