Turns a sentence or a picture into a 3D model with a UV map and textures, on your own computer.

**Windows 11:** download the `windows-x64.zip`, unpack it and start `a-real-generator.exe`. The app is not
signed, so Windows may warn you: choose "More info", then "Run anyway".

**Linux (Ubuntu 24.04 or newer):** download the `linux-x64.tar.gz`, unpack it, run
`sudo apt install libwebkit2gtk-4.1-0 libgomp1 curl`, then `./a-real-generator`.

You need an NVIDIA card (RTX 20 or newer) with about 14 GB of free graphics memory. On the first start the
app downloads 29 GB of AI files. HEIC and AVIF pictures open on Windows only.

**New in 0.1.1:** the download is much smaller. NVIDIA's libraries now come once with the AI files instead of twice.
To update, unpack this version over the old one. If text to picture worked before, nothing has to be
downloaded again.

This is an early version, tested on one computer with an RTX 3090.
