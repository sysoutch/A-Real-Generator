//! Reads the formats Windows knows and the `image` crate doesn't: HEIC from iPhones, AVIF, TIFF, GIF
//! and camera files. Windows brings the readers, so nothing has to be shipped or licensed here.

use anyhow::{anyhow, Context, Result};
use image::metadata::Orientation;
use image::{DynamicImage, RgbaImage};
use std::io::Read;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::core::{w, HRESULT, PCWSTR};
use windows::Win32::Foundation::{
    GENERIC_READ, WINCODEC_ERR_BADHEADER, WINCODEC_ERR_COMPONENTINITIALIZEFAILURE, WINCODEC_ERR_COMPONENTNOTFOUND,
    WINCODEC_ERR_UNKNOWNIMAGEFORMAT,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICBitmapFrameDecode, IWICImagingFactory,
    WICConvertBitmapSource, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::StructuredStorage::{PropVariantToUInt32, PROPVARIANT};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};

const BYTES_PER_PIXEL: u32 = 4;
/// "No suitable transform was found": the reader is there, the codec for its contents isn't.
const NO_CODEC: HRESULT = HRESULT(0xC00D5212_u32 as i32);

pub fn open(path: &Path) -> Result<DynamicImage> {
    let extension = needed_extension(path);
    let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // A thread of its own, because the caller's may already use Windows components in another way.
    std::thread::spawn(move || unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().context("Windows' picture reader did not start")?;
        let picture = read(PCWSTR(path.as_ptr()));
        CoUninitialize();
        picture
    })
    .join()
    .map_err(|_| anyhow!("Windows' picture reader crashed"))?
    .map_err(|error| match (error.downcast_ref().map(windows::core::Error::code), extension) {
        (Some(NO_CODEC | WINCODEC_ERR_COMPONENTINITIALIZEFAILURE | WINCODEC_ERR_COMPONENTNOTFOUND), Some(extension)) => anyhow!(
            "Windows needs \"HEIF Image Extensions\" and \"{extension}\" from the Microsoft Store for this picture. \
             Or save it as JPG first"
        ),
        (Some(WINCODEC_ERR_COMPONENTNOTFOUND | WINCODEC_ERR_UNKNOWNIMAGEFORMAT | WINCODEC_ERR_BADHEADER), _) => {
            anyhow!("this is not a picture, or its format is unknown")
        }
        _ => error,
    })
}

/// Not every Windows has what HEIC and AVIF pictures need. Both name their kind after a fixed mark.
fn needed_extension(path: &Path) -> Option<&'static str> {
    let mut start = [0; 12];
    std::fs::File::open(path).ok()?.read_exact(&mut start).ok()?;
    match (&start[4..8], &start[8..]) {
        (b"ftyp", b"avif" | b"avis") => Some("AV1 Video Extension"),
        (b"ftyp", _) => Some("HEVC Video Extensions"),
        _ => None,
    }
}

unsafe fn read(path: PCWSTR) -> Result<DynamicImage> {
    let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
    let decoder = factory.CreateDecoderFromFilename(path, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
    let frame = decoder.GetFrame(0)?;
    let pixels = WICConvertBitmapSource(&GUID_WICPixelFormat32bppRGBA, &frame)?;
    let (mut width, mut height) = (0, 0);
    pixels.GetSize(&mut width, &mut height)?;
    let mut bytes = vec![0; width as usize * height as usize * BYTES_PER_PIXEL as usize];
    pixels.CopyPixels(std::ptr::null(), width * BYTES_PER_PIXEL, &mut bytes)?;
    let mut picture = DynamicImage::ImageRgba8(RgbaImage::from_raw(width, height, bytes).context("the picture has no size")?);
    picture.apply_orientation(orientation(&frame).unwrap_or(Orientation::NoTransforms));
    Ok(picture)
}

/// How the camera was held, if the picture says so.
unsafe fn orientation(frame: &IWICBitmapFrameDecode) -> Option<Orientation> {
    let mut value = PROPVARIANT::default();
    frame.GetMetadataQueryReader().ok()?.GetMetadataByName(w!("System.Photo.Orientation"), &mut value).ok()?;
    Orientation::from_exif(PropVariantToUInt32(&value).ok()?.try_into().ok()?)
}
