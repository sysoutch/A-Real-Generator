// Re-runs only the UV unwrap and texture bake on a saved engine mesh (.t2mesh),
// so export settings can be changed without generating the model again.
//
//   t2_export <in.t2mesh> <out.glb> [texture_size]
#include "trellis2_capi.h"

#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <vector>

namespace {

constexpr int DEFAULT_TEXTURE_SIZE = 2048;
constexpr int REMOVE_TINY_ISLANDS = 0;
constexpr int PBR_CHANNELS = 6;

template <class T>
bool read_array(FILE * f, std::vector<T> & out, size_t count) {
    out.resize(count);
    return std::fread(out.data(), sizeof(T), count, f) == count;
}

} // namespace

int main(int argc, char ** argv) {
    if (argc < 3) {
        std::fprintf(stderr, "usage: %s IN.t2mesh OUT.glb [texture_size]\n", argv[0]);
        return 2;
    }
    const int texture_size = argc > 3 ? std::atoi(argv[3]) : DEFAULT_TEXTURE_SIZE;

    FILE * in = std::fopen(argv[1], "rb");
    if (!in) { std::fprintf(stderr, "cannot open %s\n", argv[1]); return 1; }
    char magic[8] = {0};
    uint32_t n_verts = 0, n_tris = 0;
    std::vector<float> verts, normals, pbr;
    std::vector<int> tris;
    bool ok = std::fread(magic, 1, 8, in) == 8 && std::memcmp(magic, "T2MESH03", 8) == 0 &&
              std::fread(&n_verts, 4, 1, in) == 1 && std::fread(&n_tris, 4, 1, in) == 1 &&
              read_array(in, verts, (size_t) n_verts * 3) &&
              read_array(in, normals, (size_t) n_verts * 3) &&
              read_array(in, pbr, (size_t) n_verts * PBR_CHANNELS) &&
              read_array(in, tris, (size_t) n_tris * 3);
    std::fclose(in);
    if (!ok) { std::fprintf(stderr, "not a complete textured mesh: %s\n", argv[1]); return 1; }

    char err[512] = {0};
    int length = 0;
    uint8_t * glb = t2_bake_glb(verts.data(), (int) n_verts, tris.data(), (int) n_tris,
                                pbr.data(), texture_size, REMOVE_TINY_ISLANDS,
                                &length, err, (int) sizeof err);
    if (!glb) { std::fprintf(stderr, "bake failed: %s\n", err); return 1; }

    FILE * out = std::fopen(argv[2], "wb");
    ok = out && std::fwrite(glb, 1, (size_t) length, out) == (size_t) length;
    if (out) std::fclose(out);
    t2_free_buffer(glb);
    if (!ok) { std::fprintf(stderr, "cannot write %s\n", argv[2]); return 1; }
    return 0;
}
