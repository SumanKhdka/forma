//! Windows' own codecs: WIC for HEIC/AVIF (with the HEIF and AV1 extensions from the Microsoft
//! Store) and Windows.Media.Ocr for text recognition. No extra software is bundled.

use crate::error::{Error, Result};
use image::{DynamicImage, RgbaImage};
use std::path::Path;
use std::sync::OnceLock;
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatHeif, GUID_WICPixelFormat32bppBGRA,
    GUID_WICPixelFormat32bppRGBA, IWICBitmapEncoder, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapEncoderNoCache, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, STGM_CREATE,
    STGM_WRITE,
};
use windows::core::{HSTRING, Interface};

fn win(e: windows::core::Error) -> Error {
    Error::msg(e.message().to_string())
}

/// Joins this thread to COM's multithreaded apartment (harmless if it already is).
fn com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

fn factory() -> Result<IWICImagingFactory> {
    com();
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }.map_err(win)
}

/// Whether the HEIF codec (which also reads AVIF when the AV1 extension is installed) is present.
pub fn heif_available() -> bool {
    static HAS: OnceLock<bool> = OnceLock::new();
    *HAS.get_or_init(|| {
        factory()
            .and_then(|f| {
                unsafe { f.CreateEncoder(&GUID_ContainerFormatHeif, std::ptr::null()) }.map_err(win)
            })
            .is_ok()
    })
}

/// Reads any picture WIC can decode, including HEIC and AVIF.
pub fn read(path: &Path) -> Result<DynamicImage> {
    let name = crate::error::file_name(path);
    let unreadable = |_| {
        Error::msg(format!(
            "Couldn't read {name}. HEIC and AVIF need the HEIF and AV1 Video extensions from the Microsoft Store."
        ))
    };
    let f = factory()?;
    unsafe {
        let decoder = f
            .CreateDecoderFromFilename(
                &HSTRING::from(path.as_os_str()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
            .map_err(unreadable)?;
        let frame = decoder.GetFrame(0).map_err(unreadable)?;
        let rgba = f.CreateFormatConverter().map_err(win)?;
        rgba.Initialize(
            &frame,
            &GUID_WICPixelFormat32bppRGBA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )
        .map_err(win)?;
        let (mut w, mut h) = (0u32, 0u32);
        rgba.GetSize(&mut w, &mut h).map_err(win)?;
        let mut pixels = vec![0u8; w as usize * h as usize * 4];
        rgba.CopyPixels(std::ptr::null(), w * 4, &mut pixels)
            .map_err(win)?;
        RgbaImage::from_raw(w, h, pixels)
            .map(DynamicImage::ImageRgba8)
            .ok_or_else(|| Error::msg(format!("Couldn't read {name}.")))
    }
}

/// Writes a HEIC file with Windows' HEIF encoder.
pub fn write_heic(img: &DynamicImage, path: &Path, quality: u8) -> Result<()> {
    use windows::Win32::System::Com::StructuredStorage::{IPropertyBag2, PROPBAG2};
    use windows::Win32::System::Variant::VARIANT;
    if !heif_available() {
        return Err(Error::msg(
            "Saving HEIC needs the HEIF and HEVC Video extensions from the Microsoft Store.",
        ));
    }
    let f = factory()?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    // WIC encoders take BGRA.
    let mut bgra = rgba.into_raw();
    for px in bgra.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    unsafe {
        let stream = f.CreateStream().map_err(win)?;
        stream
            .InitializeFromFilename(
                &HSTRING::from(path.as_os_str()),
                (STGM_CREATE | STGM_WRITE).0,
            )
            .map_err(win)?;
        let encoder: IWICBitmapEncoder = f
            .CreateEncoder(&GUID_ContainerFormatHeif, std::ptr::null())
            .map_err(win)?;
        encoder
            .Initialize(&stream, WICBitmapEncoderNoCache)
            .map_err(win)?;
        let mut frame = None;
        let mut options: Option<IPropertyBag2> = None;
        encoder
            .CreateNewFrame(&mut frame, &mut options)
            .map_err(win)?;
        let frame = frame.ok_or_else(|| Error::msg("Windows couldn't start the HEIC file."))?;
        if let Some(bag) = &options {
            let name = HSTRING::from("ImageQuality");
            let prop = PROPBAG2 {
                pstrName: windows::core::PWSTR(name.as_ptr() as *mut u16),
                ..Default::default()
            };
            let value = VARIANT::from(quality.clamp(1, 100) as f32 / 100.0);
            let _ = bag.Write(1, &prop, &value);
        }
        frame.Initialize(options.as_ref()).map_err(win)?;
        frame.SetSize(w, h).map_err(win)?;
        let mut format = GUID_WICPixelFormat32bppBGRA;
        frame.SetPixelFormat(&mut format).map_err(win)?;
        if format != GUID_WICPixelFormat32bppBGRA {
            // The encoder wants another layout: let WIC convert from a BGRA bitmap.
            let bitmap = f
                .CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppBGRA, w * 4, &bgra)
                .map_err(win)?;
            frame.WriteSource(&bitmap, std::ptr::null()).map_err(win)?;
        } else {
            frame.WritePixels(h, w * 4, &bgra).map_err(win)?;
        }
        frame.Commit().map_err(win)?;
        encoder.Commit().map_err(win)?;
        let _ = stream.cast::<windows::Win32::System::Com::IStream>();
    }
    Ok(())
}

// MARK: Text recognition

/// Whether Windows has an OCR language installed for the user.
pub fn ocr_available() -> bool {
    static HAS: OnceLock<bool> = OnceLock::new();
    *HAS.get_or_init(|| {
        com();
        windows::Media::Ocr::OcrEngine::TryCreateFromUserProfileLanguages().is_ok()
    })
}

/// Recognises text with Windows.Media.Ocr.
pub fn recognize_text(path: &Path) -> Result<String> {
    use windows::Graphics::Imaging::{
        BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, SoftwareBitmap,
    };
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::{FileAccessMode, StorageFile};
    com();
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().map_err(win)?;
    // The recogniser has a size limit, and reads what Windows' own decoders read: hand it a PNG.
    let mut img = crate::picture::load(path)?;
    let max = OcrEngine::MaxImageDimension().unwrap_or(10_000);
    if img.width() > max || img.height() > max {
        img = img.resize(max, max, image::imageops::FilterType::Lanczos3);
    }
    let dir = tempfile::tempdir()?;
    let png = dir.path().join("ocr.png");
    img.save_with_format(&png, image::ImageFormat::Png)?;
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(png.as_os_str()))
        .and_then(|op| op.join())
        .map_err(win)?;
    let stream = file
        .OpenAsync(FileAccessMode::Read)
        .and_then(|op| op.join())
        .map_err(win)?;
    let decoder = BitmapDecoder::CreateAsync(&stream)
        .and_then(|op| op.join())
        .map_err(win)?;
    let bitmap = decoder
        .GetSoftwareBitmapAsync()
        .and_then(|op| op.join())
        .map_err(win)?;
    let bitmap = SoftwareBitmap::ConvertWithAlpha(
        &bitmap,
        BitmapPixelFormat::Bgra8,
        BitmapAlphaMode::Premultiplied,
    )
    .map_err(win)?;
    let result = engine
        .RecognizeAsync(&bitmap)
        .and_then(|op| op.join())
        .map_err(win)?;
    let mut lines = Vec::new();
    for line in result.Lines().map_err(win)? {
        lines.push(line.Text().map_err(win)?.to_string());
    }
    let _ = stream.Close();
    Ok(lines.join("\n"))
}
