//! mesh-finish IN.t2mesh OUT.glb [--triangles N] [--texture N] [--grid N]

use anyhow::{bail, Context, Result};
use finish::{t2mesh, Settings};
use std::time::Instant;

fn main() -> Result<()> {
    let mut settings = Settings::default();
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut number = || -> Result<u32> {
            let value = args.next().with_context(|| format!("{arg} needs a number"))?;
            value.parse().with_context(|| format!("{arg}: not a number: {value}"))
        };
        match arg.as_str() {
            "--triangles" => settings.triangles = number()? as usize,
            "--texture" => settings.texture = number()?,
            "--grid" => settings.grid = number()?,
            _ if arg.starts_with("--") => bail!("unknown option {arg}"),
            _ => files.push(arg),
        }
    }
    let [input, output] = files.as_slice() else {
        bail!("usage: mesh-finish IN.t2mesh OUT.glb [--triangles N] [--texture N] [--grid N]");
    };

    let start = Instant::now();
    let source = t2mesh::parse(&std::fs::read(input).with_context(|| format!("cannot read {input}"))?)?;
    let (glb, report) = finish::finish(&source, &settings)?;
    std::fs::write(output, glb).with_context(|| format!("cannot write {output}"))?;
    println!("{report:?} seconds={:.1}", start.elapsed().as_secs_f32());
    Ok(())
}
