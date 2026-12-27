// Plain C entry points around xatlas for the Rust side (see src/unwrap.rs).
#include "xatlas.h"

#include <cstdint>
#include <cstring>
#include <cstdlib>

struct UnwrapOptions {
    uint32_t resolution;
    uint32_t padding;
    float normal_deviation;
    float roundness;
    float straightness;
    float max_cost;
    uint32_t iterations;
};

struct UnwrapResult {
    uint32_t vertex_count, index_count, chart_count, width, height;
    uint32_t * source_vertex; // which input vertex each output vertex copies
    int32_t * chart;          // piece of each output vertex, -1 for none
    float * uv;               // in texels
    uint32_t * indices;
};

template <class T>
static T * allocate(size_t count) { return (T *) std::malloc(count * sizeof(T)); }

extern "C" void finish_unwrap_free(UnwrapResult * r) {
    std::free(r->source_vertex);
    std::free(r->chart);
    std::free(r->uv);
    std::free(r->indices);
    std::memset(r, 0, sizeof *r);
}

// Copies the finished atlas out and frees it. Returns 2 when it needs more than one page.
static int take_result(xatlas::Atlas * atlas, UnwrapResult * out) {
    if (atlas->atlasCount != 1 || atlas->meshCount != 1) {
        xatlas::Destroy(atlas);
        return 2;
    }
    const xatlas::Mesh & m = atlas->meshes[0];
    out->vertex_count = m.vertexCount;
    out->index_count = m.indexCount;
    out->chart_count = atlas->chartCount;
    out->width = atlas->width;
    out->height = atlas->height;
    out->source_vertex = allocate<uint32_t>(m.vertexCount);
    out->chart = allocate<int32_t>(m.vertexCount);
    out->uv = allocate<float>((size_t) m.vertexCount * 2);
    out->indices = allocate<uint32_t>(m.indexCount);
    for (uint32_t i = 0; i < m.vertexCount; ++i) {
        out->source_vertex[i] = m.vertexArray[i].xref;
        out->chart[i] = m.vertexArray[i].chartIndex;
        out->uv[2 * i] = m.vertexArray[i].uv[0];
        out->uv[2 * i + 1] = m.vertexArray[i].uv[1];
    }
    std::memcpy(out->indices, m.indexArray, (size_t) m.indexCount * sizeof(uint32_t));
    xatlas::Destroy(atlas);
    return 0;
}

static xatlas::PackOptions pack_options(uint32_t resolution, uint32_t padding) {
    xatlas::PackOptions pack;
    pack.resolution = resolution;
    pack.padding = padding;
    return pack;
}

// Cuts a mesh into flat pieces. Returns 0 on success, 1 when the mesh is refused.
extern "C" int finish_cut(const float * positions, const float * normals, uint32_t vertex_count,
                          const uint32_t * indices, uint32_t index_count,
                          const UnwrapOptions * options, UnwrapResult * out) {
    std::memset(out, 0, sizeof *out);
    xatlas::Atlas * atlas = xatlas::Create();
    xatlas::MeshDecl mesh;
    mesh.vertexPositionData = positions;
    mesh.vertexNormalData = normals;
    mesh.vertexPositionStride = mesh.vertexNormalStride = 3 * sizeof(float);
    mesh.vertexCount = vertex_count;
    mesh.indexData = indices;
    mesh.indexCount = index_count;
    mesh.indexFormat = xatlas::IndexFormat::UInt32;
    if (xatlas::AddMesh(atlas, mesh) != xatlas::AddMeshError::Success) {
        xatlas::Destroy(atlas);
        return 1;
    }
    xatlas::ChartOptions chart;
    chart.normalDeviationWeight = options->normal_deviation;
    chart.roundnessWeight = options->roundness;
    chart.straightnessWeight = options->straightness;
    chart.maxCost = options->max_cost;
    chart.maxIterations = options->iterations;
    xatlas::Generate(atlas, chart, pack_options(options->resolution, options->padding));
    return take_result(atlas, out);
}
