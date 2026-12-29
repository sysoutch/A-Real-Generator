use cutout::{apply_mask, crop_to_object, fit, is_cut_out, keep, open, KEPT_SIDE, LONGEST_SIDE};
use image::{DynamicImage, GrayImage, Luma, Rgba, RgbaImage};
use std::path::PathBuf;

const RED: Rgba<u8> = Rgba([200, 30, 20, 255]);
const BLUE: Rgba<u8> = Rgba([20, 40, 200, 255]);

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("cutout-tests-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder.join(name)
}

/// Red on the left, blue on the right.
fn two_halves(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, _| if x < width / 2 { RED } else { BLUE })
}

#[test]
fn big_pictures_shrink_and_small_ones_stay() {
    let big = fit(&DynamicImage::ImageRgba8(two_halves(3000, 1500)));
    assert_eq!(big.dimensions(), (LONGEST_SIDE, LONGEST_SIDE / 2));
    let small = fit(&DynamicImage::ImageRgba8(two_halves(300, 200)));
    assert_eq!(small.dimensions(), (300, 200));
}

/// Photos often show the object small. It must reach the 3D engine with all the detail there is.
#[test]
fn a_small_object_in_a_big_photo_keeps_its_detail() {
    let photo = keep(&DynamicImage::ImageRgba8(two_halves(4000, 3000)));
    assert_eq!(photo.dimensions(), (KEPT_SIDE, KEPT_SIDE * 3 / 4));
    let mask = GrayImage::from_fn(1024, 768, |x, y| Luma([if (400..656).contains(&x) && (300..428).contains(&y) { 255 } else { 0 }]));
    let object = crop_to_object(&apply_mask(&photo, &mask).unwrap());
    let solid = object.pixels().filter(|p| p[3] > 250).count();
    let wanted = 512 * 256; // a quarter of the photo's width, at twice the mask's detail
    assert!((solid as f64 / wanted as f64 - 1.0).abs() < 0.05, "{solid} pixels of {wanted}");
    assert!(object.width() < 700 && object.height() < 450, "{:?}", object.dimensions());
    assert_eq!(object.get_pixel(0, 0)[3], 0, "some clear space stays around it");
}

#[test]
fn only_real_transparency_counts_as_cut_out() {
    let mut picture = two_halves(100, 100);
    assert!(!is_cut_out(&picture));
    picture.put_pixel(0, 0, Rgba([0, 0, 0, 0])); // one stray pixel is not a cutout
    assert!(!is_cut_out(&picture));
    for y in 0..100 {
        (0..20).for_each(|x| picture.put_pixel(x, y, Rgba([0, 0, 0, 0])));
    }
    assert!(is_cut_out(&picture));
}

#[test]
fn the_mask_becomes_transparency() {
    let mask = GrayImage::from_fn(50, 50, |x, _| Luma([if x < 25 { 255 } else { 0 }]));
    let cut = apply_mask(&two_halves(100, 60), &mask).unwrap();
    assert_eq!(cut.dimensions(), (100, 60));
    assert_eq!(*cut.get_pixel(10, 30), RED);
    assert_eq!(cut.get_pixel(90, 30)[3], 0);
}

#[test]
fn soft_edges_take_the_objects_colour_not_the_backgrounds() {
    // A half transparent pixel of blue background next to a solid red object.
    let mask = GrayImage::from_fn(100, 100, |x, _| Luma([match x { 0..=49 => 255, 50..=51 => 128, _ => 0 }]));
    let cut = apply_mask(&two_halves(100, 100), &mask).unwrap();
    let edge = cut.get_pixel(50, 50);
    assert!(edge[3] > 0 && edge[0] > 150 && edge[2] < 60, "edge is {edge:?}");
}

#[test]
fn an_empty_mask_is_an_error() {
    let error = apply_mask(&two_halves(100, 100), &GrayImage::new(50, 50)).unwrap_err();
    assert!(error.to_string().contains("no object"), "{error}");
}

#[test]
fn sideways_phone_photos_are_turned_upright() {
    let mut jpeg = Vec::new();
    DynamicImage::ImageRgba8(two_halves(64, 32)).to_rgb8()
        .write_to(&mut std::io::Cursor::new(&mut jpeg), image::ImageFormat::Jpeg).unwrap();
    // EXIF orientation 6: turn clockwise to view.
    let exif = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
    let mut segment = vec![0xff, 0xe1];
    segment.extend((exif.len() as u16 + 2).to_be_bytes());
    segment.extend(exif);
    jpeg.splice(2..2, segment);
    let path = scratch("sideways.jpg");
    std::fs::write(&path, jpeg).unwrap();
    let upright = open(&path).unwrap().to_rgba8();
    assert_eq!(upright.dimensions(), (32, 64));
    assert!(upright.get_pixel(16, 5)[0] > 150, "red belongs on top");
}

#[test]
fn opens_a_wrongly_named_file_and_paths_with_spaces_and_umlauts() {
    let path = scratch("schöner Stuhl.jpg"); // really a PNG
    two_halves(20, 10).save_with_format(&path, image::ImageFormat::Png).unwrap();
    assert_eq!(open(&path).unwrap().to_rgba8().dimensions(), (20, 10));
    assert!(open(&scratch("missing.png")).unwrap_err().to_string().contains("missing.png"));
}

fn sample(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pictures").join(name)
}

/// Only Windows reads HEIC, what iPhones save, and AVIF, common on websites. It also needs extensions that
/// not every computer has. Where such a picture does not open, the answer must say what to do.
fn open_if_possible(name: &str) -> Option<image::RgbaImage> {
    match open(&sample(name)) {
        Ok(picture) => Some(picture.to_rgba8()),
        Err(error) => {
            let error = format!("{error:#}");
            let excused = (name.ends_with("heic") || name.ends_with("avif")) && error.contains("save it as JPG");
            assert!(excused, "{name}: {error}");
            println!("{error}");
            None
        }
    }
}

#[test]
fn opens_phone_and_web_formats() {
    for name in ["halves.heic", "halves.avif", "halves.gif"] {
        let Some(picture) = open_if_possible(name) else { continue };
        assert_eq!(picture.dimensions(), (96, 64), "{name}");
        let (left, right) = (picture.get_pixel(10, 32), picture.get_pixel(86, 32));
        assert!(left[0] > 150 && left[2] < 90 && right[2] > 150 && right[0] < 90, "{name}: {left:?} {right:?}");
    }
}

#[test]
fn sideways_pictures_in_other_formats_are_turned_upright_once() {
    for name in ["sideways.heic", "iphone.heic", "sideways.tif"] {
        let Some(picture) = open_if_possible(name) else { continue };
        assert_eq!(picture.dimensions(), (64, 96), "{name}");
        assert!(picture.get_pixel(32, 10)[0] > 150, "{name}: red belongs on top");
    }
}

#[test]
fn a_file_that_is_no_picture_gets_a_plain_answer() {
    let path = scratch("notes.heic");
    std::fs::write(&path, "hello").unwrap();
    let error = format!("{:#}", open(&path).unwrap_err());
    assert_eq!(error, "Can't open \"notes.heic\": this is not a picture, or its format is unknown");
    let folder = path.parent().unwrap();
    assert!(open(folder).unwrap_err().to_string().ends_with("is a folder, not a picture"));
}
