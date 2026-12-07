/* Link with reentrant Qhull 8.0.2 and build with -ffp-contract=off.
 * Set ARES_QHULL_QT_ORACLE to the resulting executable for the native comparison.
 * Packing and winding follow OrcaSlicer v2.5.0, TriangleMesh.cpp:1395–1434.
 */
#include "libqhull_r.h"
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static uint32_t bits(float coordinate) {
    uint32_t output;
    memcpy(&output, &coordinate, sizeof(output));
    return output;
}

int main(void) {
    int count;
    if (scanf("%d", &count) != 1 || count < 4) return 1;
    coordT *points = calloc((size_t)count * 3, sizeof(*points));
    int *packed = calloc((size_t)count, sizeof(*packed));
    if (!points || !packed) return 1;
    for (int i = 0; i < count * 3; ++i) {
        float coordinate;
        if (scanf("%f", &coordinate) != 1) return 1;
        points[i] = coordinate;
    }
    for (int i = 0; i < count; ++i) packed[i] = -1;

    qhT context, *qh = &context;
    qh_zero(qh, stderr);
    int status = qh_new_qhull(qh, 3, count, points, False, "qhull Qt", NULL, stderr);
    if (status == 0) {
        facetT *facet;
        vertexT *vertex, **vertexp;
        int next_vertex = 0;
        FORALLfacets {
            int corners[3], corner = 0;
            float coordinates[3][3];
            FOREACHvertex_(facet->vertices) {
                if (corner == 3) return 1;
                int id = qh_pointid(qh, vertex->point);
                if (id < 0 || id >= count) return 1;
                for (int axis = 0; axis < 3; ++axis)
                    coordinates[corner][axis] = (float)points[3 * id + axis];
                if (packed[id] < 0) {
                    packed[id] = next_vertex++;
                    printf("v %" PRIx32 " %" PRIx32 " %" PRIx32 "\n",
                           bits(coordinates[corner][0]), bits(coordinates[corner][1]),
                           bits(coordinates[corner][2]));
                }
                corners[corner++] = packed[id];
            }
            if (corner != 3) return 1;

            float u[3], v[3];
            for (int axis = 0; axis < 3; ++axis) {
                u[axis] = coordinates[1][axis] - coordinates[0][axis];
                v[axis] = coordinates[2][axis] - coordinates[1][axis];
            }
            float x = u[1] * v[2] - u[2] * v[1];
            float y = u[2] * v[0] - u[0] * v[2];
            float z = u[0] * v[1] - u[1] * v[0];
            if (x * facet->normal[0] + y * facet->normal[1] + z * facet->normal[2] < 0) {
                int tmp = corners[1];
                corners[1] = corners[2];
                corners[2] = tmp;
            }
            printf("f %d %d %d %" PRIx32 " %" PRIx32 " %" PRIx32 "\n",
                   corners[0], corners[1], corners[2], bits(facet->normal[0]),
                   bits(facet->normal[1]), bits(facet->normal[2]));
        }
        puts("end");
    }

    int remaining, total;
    qh_freeqhull(qh, !qh_ALL);
    qh_memfreeshort(qh, &remaining, &total);
    free(packed);
    free(points);
    return status;
}
