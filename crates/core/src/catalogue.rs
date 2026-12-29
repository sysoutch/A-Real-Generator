//! The files the app needs, pinned to exact versions so they cannot change under us.
//! Only parts whose licence leaves selling the results free.

use serde::Serialize;
use std::path::{Path, PathBuf};

pub struct Download {
    pub url: String,
    /// Relative to the models folder, or for an archive just its name.
    pub path: &'static str,
    pub size: u64,
    pub sha256: &'static str,
    /// Set for an archive with programs or libraries: the file in it that shows it is unpacked.
    pub key_file: Option<&'static str>,
}

pub struct Pack {
    pub id: &'static str,
    pub name: &'static str,
    pub purpose: &'static str,
    pub made_of: &'static str,
    pub licence: &'static str,
    pub files: Vec<Download>,
}

/// What the window shows about a pack.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct PackState {
    pub id: &'static str,
    pub name: &'static str,
    pub purpose: &'static str,
    pub made_of: &'static str,
    pub licence: &'static str,
    pub size: u64,
    /// Bytes still to fetch.
    pub missing: u64,
    pub ready: bool,
}

const TRELLIS: &str = "LocalAI-io/TRELLIS.2-4B-GGUF/resolve/8d55d0a0fe41c6328c1e8d8c1b3efd235defdaa0";
const TRELLIS_1: &str = "LocalAI-io/TRELLIS-image-large-GGUF/resolve/c3d49c47f8e24140f167d697ed2eb16f8003e628";
const DINO: &str = "LocalAI-io/dinov3-vitl16-pretrain-lvd1689m-GGUF/resolve/8d8cfe73c35bd9e5886f19eebf052173556f93c8";
const Z_IMAGE: &str = "leejet/Z-Image-Turbo-GGUF/resolve/c61c0e422dc8b541b7548cf33a4ef8302b0f8085";
const QWEN: &str = "Qwen/Qwen3-4B-GGUF/resolve/bc640142c66e1fdd12af0bd68f40445458f3869b";
const Z_IMAGE_VAE: &str = "Comfy-Org/z_image_turbo/resolve/6fc90a3b1b653e935a0d175e260736de25b84df5/split_files/vae";
const BIREFNET: &str = "onnx-community/BiRefNet-ONNX/resolve/534d3c82d3bb8b2f0867db6dfbc3a525b8e42f67/onnx";
const SD_CPP: &str = "https://github.com/leejet/stable-diffusion.cpp/releases/download/master-1338-f59e0ce";

fn file(source: &str, name: &str, path: &'static str, size: u64, sha256: &'static str) -> Download {
    Download { url: format!("https://huggingface.co/{source}/{name}"), path, size, sha256, key_file: None }
}

fn archive(name: &'static str, key_file: &'static str, size: u64, sha256: &'static str) -> Download {
    Download { url: format!("{SD_CPP}/{name}"), path: name, size, sha256, key_file: Some(key_file) }
}

pub fn packs() -> Vec<Pack> {
    let trellis = |path: &'static str, size, sha| file(TRELLIS, path.trim_start_matches("trellis/"), path, size, sha);
    vec![
        Pack {
            id: "shape",
            name: "3D models",
            purpose: "Builds the shape and paints it",
            made_of: "TRELLIS.2, DINOv3",
            licence: "MIT and DINOv3 licence",
            files: vec![
                file(DINO, "dino_f16.gguf", "trellis/dino_f16.gguf", 606992192, "385d8186a38a2328ec740fb2ac1f33f9194d8774efc7ccafd4aa2e51cf5f6450"),
                file(TRELLIS_1, "ss_dec_f16.gguf", "trellis/ss_dec_f16.gguf", 147379616, "9c2210b7ed830fdc8286961a8189878ff5bcfd3bfc83ab4eacee005d293d2185"),
                trellis("trellis/ss_flow_f16.gguf", 2615168864, "1dded5b74237d24e6876a642a26f90b43742e3554418573860f810e3bbe61e8c"),
                trellis("trellis/slat_flow_f16.gguf", 2615319424, "2f94bad7b1c524ad8c01943bc38fcc0c314e7d482ce896f3c6e96eb6e7cec15c"),
                trellis("trellis/slat_flow_1024_f16.gguf", 2615319424, "b6a2270131e2e9235e9b6cb525193eb85ae132fa5af3274322aacd39e40a6bc5"),
                trellis("trellis/shape_dec_f16.gguf", 948745408, "6fe53f1d7763dabf7c8d72bc38f4053d87fde6f65bf17a9d378d27edb39d3530"),
                trellis("trellis/shape_enc_f16.gguf", 709034048, "3ec80ff580987fcdb9bc594fc8b6fda890d63101ca442eb2b26f5dc315e8696c"),
                trellis("trellis/tex_dec_f16.gguf", 948713856, "afd304f4dfcb8c94df851b85519b415b99f04070f7d29de1320c50631b1be4e0"),
                trellis("trellis/tex_slat_flow_512_f16.gguf", 2615421184, "89a081b7f5487a5b31f03d240e4d959a56db0cc2c46c327230097a2554da52ae"),
                trellis("trellis/tex_slat_flow_1024_f16.gguf", 2615421184, "bbb55b0910c7929aac5e0612a9bb15113837a2c674cafb9f0f170eda8b5558a8"),
            ],
        },
        Pack {
            id: "cutout",
            name: "Background removal",
            purpose: "Cuts the object out of a picture",
            made_of: "BiRefNet",
            licence: "MIT",
            files: vec![file(BIREFNET, "model_fp16.onnx", "cutout/birefnet_fp16.onnx", 489666272, "3654c741eb80bd926ada8fed1713b506ccf8d30eb1f6487e87eb9f234f33df09")],
        },
        Pack {
            id: "picture",
            name: "Pictures from text",
            purpose: "Turns a sentence into a picture",
            made_of: if cfg!(windows) { "Z-Image-Turbo, Qwen3, stable-diffusion.cpp" } else { "Z-Image-Turbo, Qwen3" },
            licence: if cfg!(windows) { "Apache 2.0 and MIT" } else { "Apache 2.0" },
            files: [
                file(Z_IMAGE, "z_image_turbo-Q8_0.gguf", "image/z_image_turbo-Q8_0.gguf", 6577440704, "df1c5baa86d1398c979495a6072dbcee79444fdb884a2445582ba0769c44e9a1"),
                file(QWEN, "Qwen3-4B-Q8_0.gguf", "image/Qwen3-4B-Q8_0.gguf", 4280404704, "8c2f07f26af9747e41988551106f149b03eb9b5cb6df636027b6bf6278473300"),
                file(Z_IMAGE_VAE, "ae.safetensors", "image/ae.safetensors", 335304388, "afc8e28272cd15db3919bacdb6918ce9c1ed22e96cb12c4d5ed0fba823529e38"),
            ]
            .into_iter()
            .chain(picture_engine())
            .collect(),
        },
        Pack {
            id: "graphics",
            name: "Graphics card support",
            purpose: "Lets the app use your NVIDIA card",
            made_of: if cfg!(windows) { "NVIDIA CUDA" } else { "NVIDIA CUDA, stable-diffusion.cpp" },
            licence: if cfg!(windows) { "NVIDIA CUDA licence" } else { "NVIDIA CUDA licence and MIT" },
            files: vec![graphics_libraries()],
        },
    ]
}

// The 3D engine and the picture engine need the same big NVIDIA libraries, so they are fetched once and shared.
// The picture engine's release page has them apart for Windows, but in one archive with the engine for Linux.

#[cfg(windows)]
fn picture_engine() -> Option<Download> {
    let sha256 = "31c878266680861fa26f1986e825eca6032633818f90a70a73f12608dad9e570";
    Some(archive("sd-master-f59e0ce-bin-win-cuda12-x64.zip", "sd-cli.exe", 526348278, sha256))
}

#[cfg(windows)]
fn graphics_libraries() -> Download {
    let sha256 = "fe20366827d357c00797eebb58244dddab7fd9a348d70090c3871004c320f38d";
    archive("cudart-sd-bin-win-cu12-x64.zip", "cublasLt64_12.dll", 563452046, sha256)
}

#[cfg(not(windows))]
fn picture_engine() -> Option<Download> {
    None
}

#[cfg(not(windows))]
fn graphics_libraries() -> Download {
    let sha256 = "820db8bc223a38f1aff9b7a6778eba87bfaa0f2f824ab0674d1137acf6e6e67b";
    archive("sd-master-f59e0ce-bin-Linux-Ubuntu-24.04-x86_64-cuda12.zip", "sd-cli", 1179212975, sha256)
}

/// Where a download is collected until it is complete and checked.
pub fn part_path(download: &Download, models: &Path) -> PathBuf {
    let name = if download.key_file.is_some() { format!("unpack/{}", download.path) } else { download.path.to_string() };
    models.join(name + ".part")
}

fn have(path: &Path) -> u64 {
    path.metadata().map_or(0, |m| m.len())
}

/// Whether a file is in place, or an archive unpacked into `engines`. Checked by size; the checksum was verified when it was fetched.
pub fn is_ready(download: &Download, models: &Path, engines: &Path) -> bool {
    match download.key_file {
        Some(key_file) => engines.join(key_file).exists(),
        None => have(&models.join(download.path)) == download.size,
    }
}

pub fn state(pack: &Pack, models: &Path, engines: &Path) -> PackState {
    let missing = pack
        .files
        .iter()
        .filter(|f| !is_ready(f, models, engines))
        .map(|f| f.size.saturating_sub(have(&part_path(f, models))))
        .sum();
    PackState {
        id: pack.id,
        name: pack.name,
        purpose: pack.purpose,
        made_of: pack.made_of,
        licence: pack.licence,
        size: pack.files.iter().map(|f| f.size).sum(),
        missing,
        ready: pack.files.iter().all(|f| is_ready(f, models, engines)),
    }
}
