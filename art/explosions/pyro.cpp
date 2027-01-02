// Offline compressible fire study. Density, heat and fuel advect with
// velocity. Confinement restores curl lost during trilinear resampling.
#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <random>
#include <vector>
using namespace std;
struct V {
  float x, y, z;
  V operator+(V b) const { return {x + b.x, y + b.y, z + b.z}; }
  V operator-(V b) const { return {x - b.x, y - b.y, z - b.z}; }
  V operator*(float s) const { return {x * s, y * s, z * s}; }
  float dot(V b) const { return x * b.x + y * b.y + z * b.z; }
  float len() const { return sqrtf(dot(*this)); }
  V unit() const { return *this * (1 / (len() + 1e-6f)); }
  V cross(V b) const {
    return {y * b.z - z * b.y, z * b.x - x * b.z, x * b.y - y * b.x};
  }
};
constexpr int N = 104, H = N / 2, L = N * N, C = N * L;
V vel[C], vnext[C], f[C], fnxt[C], curl[C];
float mag[C], p[C], pn[C], divg[C];
inline V sample(V *grid, float x, float y, float z) {
  x = clamp(x, 0.f, N - 1.001f);
  y = clamp(y, 0.f, N - 1.001f);
  z = clamp(z, 0.f, N - 1.001f);
  int i = int(x) + int(y) * N + int(z) * L;
  x -= int(x);
  y -= int(y);
  z -= int(z);
  auto row = [&](int k) { return grid[k] * (1 - x) + grid[k + 1] * x; };
  return (row(i) * (1 - y) + row(i + N) * y) * (1 - z) +
         (row(i + L) * (1 - y) + row(i + L + N) * y) * z;
}
#define LOOP                                                                   \
  for (int z = 1; z < N - 1; z++)                                              \
    for (int y = 1; y < N - 1; y++)                                            \
      for (int x = 1; x < N - 1; x++)
#define I (x + y * N + z * L)
float noise[64 * 64 * 64];
float val(V a) {
  int x = floorf(a.x), y = floorf(a.y), z = floorf(a.z);
  auto soft = [](float t) { return t * t * (3 - 2 * t); };
  float u = soft(a.x - x), v = soft(a.y - y), w = soft(a.z - z);
  auto row = [&](int j, int k) {
    int i = (j & 63) * 64 + (k & 63) * 4096;
    return noise[i + (x & 63)] * (1 - u) + noise[i + ((x + 1) & 63)] * u;
  };
  return ((1 - v) * row(y, z) + v * row(y + 1, z)) * (1 - w) +
         ((1 - v) * row(y, z + 1) + v * row(y + 1, z + 1)) * w;
}
void step(int tick) {
  LOOP {
    int i = I;
    V d = vel[i] * 0.46f;
    vnext[i] = sample(vel, x - d.x, y - d.y, z - d.z) * 0.974f;
    V a = sample(f, x - d.x, y - d.y, z - d.z);
    float burn = min(a.z, a.y * .046f);
    fnxt[i] = {a.x * .991f + burn * .38f, a.y * .974f + burn * 1.18f,
               a.z - burn};
  }
  LOOP {
    int i = I;
    V a = vnext[i + 1] - vnext[i - 1], b = vnext[i + N] - vnext[i - N],
      c = vnext[i + L] - vnext[i - L];
    curl[i] = V{b.z - c.y, c.x - a.z, a.y - b.x} * .5f;
    mag[i] = curl[i].len();
  }
  LOOP {
    int i = I;
    V g = {mag[i + 1] - mag[i - 1], mag[i + N] - mag[i - N],
           mag[i + L] - mag[i - L]};
    vel[i] = vnext[i] + g.unit().cross(curl[i]) * 0.34f;
    f[i] = fnxt[i];
  }
  LOOP {
    int i = I;
    divg[i] = .5f * (vel[i + 1].x - vel[i - 1].x + vel[i + N].y - vel[i - N].y +
                     vel[i + L].z - vel[i - L].z) -
              min(.33f, fnxt[i].z * .52f);
  }
  for (int it = 0; it < 8; it++) {
    float *a = it % 2 ? pn : p, *b = it % 2 ? p : pn;
    LOOP {
      int i = I;
      b[i] = (a[i + 1] + a[i - 1] + a[i + N] + a[i - N] + a[i + L] + a[i - L] -
              divg[i]) *
             (1.f / 6);
    }
  }
  LOOP {
    int i = I;
    vel[i] =
        vel[i] -
        V{p[i + 1] - p[i - 1], p[i + N] - p[i - N], p[i + L] - p[i - L]} * .5f;
  }
}
constexpr int W = 256;
unsigned char out[W * W * 3];
int main(int argc, char **argv) {
  mt19937 rng(argc > 1 ? atoi(argv[1]) : 107);
  auto rnd = [&]() { return rng() * (1.f / 4294967296.f); };
  for (float &q : noise)
    q = rnd() - .5f;
  V jets[21];
  float power[21];
  for (int j = 0; j < 21; j++) {
    jets[j] = V{rnd() - .5f, rnd() - .5f, rnd() - .5f}.unit();
    power[j] = 1.7f + 5.8f * rnd();
  }
  LOOP {
    int i = I;
    V a = {float(x - H), float(y - H), float(z - H)};
    float r = a.len();
    V dir = a.unit();
    float edge = 9 - r + 4 * val(a * .21f);
    V v = dir * (3.3f * expf(-r * r * .0018f));
    for (int j = 0; j < 21; j++) {
      float amount = max(0.f, dir.dot(jets[j]));
      amount *= amount;
      amount *= amount;
      amount *= amount;
      amount *= amount;
      amount *= amount;
      v = v + jets[j] * (amount * power[j] * expf(-r * r * .004f));
      edge += amount * 3;
    }
    V jitter = {val(a * .16f), val(a * .16f + V{5, 11, 1}),
                val(a * .16f + V{12, 2, 7})};
    vel[i] = v + jitter * (7.6f * expf(-r * r * .0025f));
    if (edge > 0) {
      float d = clamp(edge * .6f, 0.f, 1.f);
      f[i] = {2.9f * d, (1.47f + 1.07f * val(a * .19f)) * d,
              d * (.48f + val(a * .13f))};
    }
  }
  for (int j = 0; j < 48; j++) {
    float t = j / 47.f;
    for (int y = 0; y < W; y++)
      for (int x = 0; x < W; x++) {
        float u = (x + .5f) * N / W, v = (y + .5f) * N / W;
        V ray = {0, 0, 0};
        float tr = 1;
        for (int z = N - 2; z > 0; z--) {
          V a = sample(f, u, v, z);
          if (a.x < .003)
            continue;
          V q = V{u - H, v - H, float(z - H)} * (.59f / (.72f + t));
          V slow = q * .29f + V{t, -t, 2 * t};
          V shift =
              V{val(slow), val(slow + V{2, 8, 9}), val(slow + V{12, 22, 9})} *
              (2.5f + 6.f * t);
          shift = shift + V{val(q), val(q + V{7, 8, 2}), val(q + V{3, 12, 4})} *
                              (.79f + t);
          a = sample(f, u + shift.x, v + shift.y, z + shift.z);
          float grain = val(q) + .51f * val(q * 2.1f) + .29f * val(q * 4.7f);
          float heat =
              max(0.f, (a.y + .32f * grain + .48f * val(slow + V{11, 13, 4}) -
                        .075f - .16f * t * t) *
                           (1.03f + .41f * t));
          float opacity = 1 - expf(-a.x * max(.02f, .28f + .45f * grain));
          float hot = heat * heat;
          V burn = {hot * hot * 2.05f, hot * hot * hot * .48f,
                    hot * hot * hot * hot * .054f};
          V smoke = V{.047f, .045f, .051f} * (.48f + max(0.f, grain));
          ray = ray + (burn + smoke) * (opacity * tr);
          tr *= 1 - opacity;
        }
        float fade = clamp((1 - t) * 4, 0.f, 1.f);
        int k = 3 * (y * W + x);
        for (float a : {ray.x, ray.y, ray.z})
          out[k++] = 255 * powf((1 - expf(-a * fade)) * fade, .52f);
      }
    fwrite(out, 1, sizeof(out), stdout);
    if (j < 47) {
      step(j);
      if (j < 3)
        step(j);
    }
  }
}
