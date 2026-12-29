"""Generates the effect textures of Astra Visuals (white RGB, light in alpha; tinted by vertex colour).

Run: python tools/fx_textures.py   (from mods/astra-visuals). Deterministic (fixed seeds).
"""
import os

import numpy as np
from PIL import Image

OUT = os.path.join(os.path.dirname(__file__), "..", "src", "main", "resources", "assets", "astra_visuals", "textures", "fx")


def save(name, alpha):
    a = np.clip(alpha, 0, 1)
    img = np.zeros(a.shape + (4,), np.uint8)
    img[..., :3] = 255
    img[..., 3] = np.round(a * 255).astype(np.uint8)
    Image.fromarray(img, "RGBA").save(os.path.join(OUT, name + ".png"), optimize=True)


def smooth_periodic(x, width):
    """Circular gaussian blur of a 1D array (keeps it tileable)."""
    n = len(x)
    k = np.exp(-0.5 * ((np.arange(n) - n // 2) / width) ** 2)
    k = np.roll(k / k.sum(), -(n // 2))
    return np.real(np.fft.ifft(np.fft.fft(x) * np.fft.fft(k)))


def norm(x):
    return (x - x.min()) / (x.max() - x.min())


def smoothstep(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0, 1)
    return t * t * (3 - 2 * t)


def periodic_blur2d(x, wx, wy):
    """Gaussian blur on a torus (tileable in both directions)."""
    h, w = x.shape
    ky = np.exp(-0.5 * ((np.arange(h) - h // 2) / wy) ** 2)
    kx = np.exp(-0.5 * ((np.arange(w) - w // 2) / wx) ** 2)
    k = np.roll(np.roll(np.outer(ky, kx), -(h // 2), 0), -(w // 2), 1)
    return np.real(np.fft.ifft2(np.fft.fft2(x) * np.fft.fft2(k / k.sum())))


def aurora():
    """Soft auroral veil for the sky dome, tileable in U and V: large slow glow clouds with faint
    vertical rays (streaks are long in V, thin in U). Kept low-contrast: the shape of the sky band
    comes from vertex alpha (Aurora.java); this only adds the soft structure inside it."""
    w, h = 512, 256
    rng = np.random.default_rng(11)
    clouds = norm(periodic_blur2d(rng.random((h, w)), 34, 22))
    folds = norm(periodic_blur2d(rng.random((h, w)), 9, 40))           # soft vertical folds
    rays = norm(periodic_blur2d(rng.random((h, w)), 1.6, 26)) ** 1.6   # thin streaks
    a = 0.30 + 0.70 * clouds ** 1.3
    a *= 0.70 + 0.30 * folds
    a *= 0.82 + 0.18 * rays
    save("aurora", norm(a) * 0.85 + 0.15)


def glow():
    """Firefly: hot core plus wide soft halo."""
    n = 64
    c = (np.arange(n) + 0.5 - n / 2) / (n / 2)
    r = np.sqrt(c[None, :] ** 2 + c[:, None] ** 2)
    a = np.exp(-(r / 0.12) ** 2) + 0.45 * np.exp(-(r / 0.45) ** 2)
    save("glow", a * smoothstep(1.0, 0.85, r) / a.max())


def sparkle():
    """Four-pointed star with a soft centre."""
    n = 64
    c = (np.arange(n) + 0.5 - n / 2) / (n / 2)
    x, y = np.abs(c[None, :]), np.abs(c[:, None])
    r = np.sqrt(x * x + y * y)
    rays = np.exp(-x / 0.035) * (1 - y) ** 2.5 + np.exp(-y / 0.035) * (1 - x) ** 2.5
    a = rays + np.exp(-(r / 0.16) ** 2) + 0.25 * np.exp(-(r / 0.4) ** 2)
    save("sparkle", np.clip(a, 0, 1) * smoothstep(1.0, 0.9, r))


def trail():
    """Ribbon: bright core across V, soft edges, faint streaks along U (tileable in U)."""
    w, h = 128, 32
    rng = np.random.default_rng(3)
    streaks = 0.75 + 0.25 * norm(smooth_periodic(rng.random(w), 2))
    v = (np.arange(h) + 0.5) / h * 2 - 1
    across = np.exp(-(v / 0.3) ** 2) + 0.55 * np.exp(-(v / 0.7) ** 2)
    a = across[:, None] * streaks[None, :] * smoothstep(1.0, 0.8, np.abs(v))[:, None]
    save("trail", a / a.max())


def sigil():
    """Jump circle: double ring, rune ticks and the Astra diamond in the middle."""
    n = 256
    c = (np.arange(n) + 0.5 - n / 2) / (n / 2)
    x, y = c[None, :], c[:, None]
    r = np.sqrt(x * x + y * y)
    ang = np.arctan2(y, x)

    def ring(radius, width):
        return np.exp(-((r - radius) / width) ** 2)

    a = ring(0.92, 0.025) + 0.7 * ring(0.80, 0.012) + 0.35 * np.exp(-((r - 0.86) / 0.08) ** 2)
    ticks = (np.cos(ang * 24) > 0.93) * smoothstep(0.80, 0.82, r) * smoothstep(0.92, 0.89, r)
    a += 0.8 * ticks
    runes = (np.abs(np.sin(ang * 8)) < 0.12) * smoothstep(0.55, 0.58, r) * smoothstep(0.74, 0.71, r)
    a += 0.6 * runes + 0.5 * ring(0.6, 0.01)
    diamond = np.abs(x) + np.abs(y)
    a += 0.9 * np.exp(-((diamond - 0.32) / 0.015) ** 2) + 0.35 * np.exp(-(diamond / 0.18) ** 2)
    save("sigil", np.clip(a, 0, 1) * smoothstep(1.0, 0.97, r))


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    for f in (aurora, glow, sparkle, trail, sigil):
        f()
    print("written to", os.path.abspath(OUT))
