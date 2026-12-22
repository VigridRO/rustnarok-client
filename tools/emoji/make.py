#!/usr/bin/env python3
"""Draws Vigrid's own emoji (vector art, none of the game's) into assets/emoji.png: a cell of 74x42 at 4x each, five a
row, in the order of KINDS, which `EMOJI` in src/ui/glass.rs repeats; and their motion into assets/emoji_moves.png: a row
an emoji, FRAMES cells at 2x each. Needs a Chromium: make.py <chromium> [folder]"""
import math, pathlib, re, subprocess, sys, tempfile
DEFS = '''<defs>
<radialGradient id="b" cx=".4" cy=".28" r=".85"><stop offset="0" stop-color="#fff"/><stop offset=".62" stop-color="#fffdfb"/><stop offset="1" stop-color="#ecdcd8"/></radialGradient>
<linearGradient id="ink" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#59617c"/><stop offset=".45" stop-color="#262b3d"/><stop offset="1" stop-color="#0f121c"/></linearGradient>
<linearGradient id="steel" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#e6ebfa"/><stop offset=".45" stop-color="#8f99bd"/><stop offset="1" stop-color="#4d577d"/></linearGradient>
<radialGradient id="heart" cx=".32" cy=".25" r=".9"><stop offset="0" stop-color="#ff9a86"/><stop offset=".35" stop-color="#f0483f"/><stop offset="1" stop-color="#a5161f"/></radialGradient>
<linearGradient id="rage" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ff5a45"/><stop offset="1" stop-color="#b3161c"/></linearGradient>
<linearGradient id="water" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#d6f3ff"/><stop offset=".5" stop-color="#5fb8f2"/><stop offset="1" stop-color="#1f6fc0"/></linearGradient>
<linearGradient id="gold" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffeeb0"/><stop offset=".5" stop-color="#f3b93f"/><stop offset="1" stop-color="#b87416"/></linearGradient>
<radialGradient id="head" cx=".38" cy=".28" r=".85"><stop offset="0" stop-color="#fff3c8"/><stop offset=".55" stop-color="#ffd980"/><stop offset="1" stop-color="#e6a748"/></radialGradient>
<radialGradient id="glow" cx=".42" cy=".34" r=".7"><stop offset="0" stop-color="#fffde4"/><stop offset=".6" stop-color="#ffe36b"/><stop offset="1" stop-color="#f7b52c"/></radialGradient>
<radialGradient id="puff" cx=".4" cy=".3" r=".8"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#c3cbdc"/></radialGradient>
<radialGradient id="burst" cx=".5" cy=".5" r=".6"><stop offset="0" stop-color="#ffb03a"/><stop offset="1" stop-color="#ec3f22"/></radialGradient>
<linearGradient id="help" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ee4b48"/><stop offset="1" stop-color="#a81c2b"/></linearGradient>
</defs>'''
# The bubble and its tail are one outline, so the rim never crosses the join.
BUBBLE = '<path d="M37 5.5C48 5.5 56.500 11.600 56.500 19.800C56.500 26 51.700 31 44.800 33.100C45.600 35.200 47.600 37.300 51 38.800C45.600 39.400 40.600 37.600 38.300 34.100L37 34.100C26 34.100 17.500 28 17.500 19.800C17.500 11.600 26 5.500 37 5.500Z" fill="url(#b)" stroke="#7d5b58" stroke-width="1.300" stroke-linejoin="round"/><path d="M22.500 14.500C25.300 10.400 30.500 8.200 36 8" fill="none" stroke="#fff" stroke-width="1.600" stroke-linecap="round"/>'
def halo(shape, width): return f'<g stroke="#fff" stroke-width="{width}" stroke-linejoin="round" stroke-linecap="round">{shape}</g>'
BANG = '<path d="M33.300 3.600C33.300 1.700 34.800 .9 37 .9S40.700 1.700 40.700 3.600L39.200 18.400C39 20 38.200 20.600 37 20.600S35 20 34.800 18.400Z"/><circle cx="37" cy="26.300" r="3.200"/>'
HOOK = 'M29.500 9.800C30.300 5.400 34.200 2.900 38.600 3.200C43.400 3.500 47 6.500 46.600 10.700C46.200 14.900 42.300 15.900 40 18.200C39.100 19.100 38.900 20 38.900 21.100'
HEART = '<path d="M37 30C30 25.200 24.800 20.900 24.800 15.700C24.800 12 27.500 9.700 30.700 9.700C33.500 9.700 35.700 11.200 37 13.500C38.300 11.200 40.500 9.700 43.300 9.700C46.500 9.700 49.200 12 49.200 15.700C49.200 20.900 44 25.200 37 30Z" fill="url(#heart)" stroke="#7c0f18" stroke-width="1.200" stroke-linejoin="round"/><path d="M27.800 16.300C27.700 14 29 12.500 31 12.300" fill="none" stroke="#ffe3da" stroke-width="2" stroke-linecap="round"/><path d="M46.800 17.500C46 20.300 43.500 22.800 40.600 25" fill="none" stroke="#ff8f7c" stroke-width="1" stroke-linecap="round" opacity=".7"/>'
# One bent vein, turned into the four corners.
VEIN = 'M-9.600 -2.900C-6 -2.700 -2.900 -5.400 -3.100 -9'
VEINS = ''.join(f'<path transform="translate(37 19.800) rotate({r}) scale(1.120)" d="{VEIN}"/>' for r in (0, 90, 180, 270))
FACE = '''<ellipse cx="26" cy="22.600" rx="3.200" ry="1.900" fill="#ff9c98" opacity=".8"/><ellipse cx="48" cy="22.600" rx="3.200" ry="1.900" fill="#ff9c98" opacity=".8"/>
<g fill="#33191a"><ellipse cx="30.300" cy="16.300" rx="2.700" ry="3.700"/><ellipse cx="43.700" cy="16.300" rx="2.700" ry="3.700"/></g>
<g fill="#a3452f"><ellipse cx="30.300" cy="18.200" rx="1.700" ry="1.400"/><ellipse cx="43.700" cy="18.200" rx="1.700" ry="1.400"/></g>
<g fill="#fff"><circle cx="31.200" cy="14.700" r="1.150"/><circle cx="44.600" cy="14.700" r="1.150"/></g>
<path d="M31.800 23.200C33.300 27.300 40.700 27.300 42.200 23.200C39 24.300 35 24.300 31.800 23.200Z" fill="#c93838" stroke="#6e1a1e" stroke-width="1.100" stroke-linejoin="round"/><path d="M34.500 26.100C36 25.300 38 25.300 39.500 26.100C38 26.900 36 26.900 34.500 26.100Z" fill="#ff9a92"/>'''
# HELP: slab letters as plain polygons, each at its own height as the game's bounce.
H = 'M0 0H6.500V3H5V8.600H10V3H8.500V0H15V3H13.500V18H15V21H8.500V18H10V12H5V18H6.500V21H0V18H1.500V3H0Z'
Eb = 'M0 7C0 2.700 2.600 0 6.300 0C10 0 12.300 2.600 12.300 6.500V8.200H3.900C4.200 10.200 5.300 11.200 7 11.200C8.300 11.200 9.300 10.700 10.200 9.900L12 12.200C10.700 13.500 9 14.200 6.700 14.200C2.600 14.200 0 11.400 0 7ZM3.900 5.500H8.600C8.500 3.900 7.700 2.900 6.300 2.900S4.100 3.900 3.900 5.500Z'
L = 'M0 0H5.500V17H7V20H0V17H1.500V3H0Z'
P = 'M0 0H5V1.600C5.900 .5 7.100 0 8.500 0C11.900 0 14 2.800 14 7S11.800 14.100 8.400 14.100C7.100 14.100 6 13.600 5.200 12.700V17H6.700V20H0V17H1.500V3H0ZM5.200 7C5.200 9.600 6 11 7.700 11S10.200 9.600 10.200 7S9.400 3.100 7.700 3.100S5.200 4.500 5.200 7Z'
WORD = ''.join(f'<path transform="translate({x} {y})" d="{d}" fill-rule="evenodd"/>' for x, y, d in ((8.5, 7, H), (25.4, 13.8, Eb), (39.9, 8, L), (49.6, 14, P)))
SKIN, SKIN_RIM, LINE = '#ffd2b0', '#8c4a38', '#3a1f22'
def path(d, colour, width, more=''): return f'<path d="{d}" fill="none" stroke="{colour}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round" {more}/>'
def limb(lines, width, fill=SKIN, rim=SKIN_RIM, edge=1.2):
    """Round-ended strokes with one outline about them all: fingers."""
    return ''.join(path(d, rim, w + edge * 2) for d, w in ((d, width) for d in lines)) + ''.join(path(d, fill, width) for d in lines)
def drop(x, y, size=1, turn=0): return f'<g transform="translate({x} {y}) rotate({turn}) scale({size})"><path d="M0 -9C1.800 -4.300 5.200 -.800 5.200 3.200C5.200 6.300 2.900 8.500 0 8.500S-5.200 6.300 -5.200 3.200C-5.200 -.800 -1.800 -4.300 0 -9Z" fill="url(#water)" stroke="#174f8c" stroke-width="{1.1/size:.2f}" stroke-linejoin="round"/><path d="M-2.700 2.800C-2.700 4.500 -1.800 5.700 -.500 6.100" fill="none" stroke="#fff" stroke-width="1.300" stroke-linecap="round"/></g>'
def arcs(y, w=3.4, colour=LINE): return path(f'M{30.3-w} {y+1.6}Q30.300 {y-3.4} {30.3+w} {y+1.6}M{43.7-w} {y+1.6}Q43.700 {y-3.4} {43.7+w} {y+1.6}', colour, 1.9)
BLUSH = '<g fill="#ff9c98" opacity=".75"><ellipse cx="25" cy="22.400" rx="3" ry="1.700"/><ellipse cx="49" cy="22.400" rx="3" ry="1.700"/></g>'
def star(cx, cy, points): return 'M' + 'L'.join(f'{cx+r*__import__("math").sin(a*0.0174533):.2f} {cy-r*__import__("math").cos(a*0.0174533):.2f}' for a, r in points) + 'Z'
def spikes(cx, cy, out, inn, n, turn=0): return star(cx, cy, [(turn + i * 180 / n, (out[(i // 2) % len(out)] if i % 2 == 0 else inn)) for i in range(2 * n)])
def bangs(x, y, h, gap=6.5, w=1.9): return ''.join(f'<path d="M{x+i*gap} {y}h{w*2}L{x+i*gap+w*1.4} {y+h*.66}h-{w*.8}Z"/><circle cx="{x+i*gap+w}" cy="{y+h*.9}" r="{w*.95}"/>' for i in (0, 1))
NOTE = '<ellipse transform="rotate(-22 29 24.500)" cx="29" cy="24.500" rx="5" ry="3.900"/><path d="M32 24.500V4.500H34.600C35.200 9 40.600 10 40.400 15.400C40.300 17 39.700 18.200 38.900 19C39.200 14.800 37 13.200 34.600 12.600V24.500Z"/>'
DOLLAR = 'M43 13.600C42.200 11.200 40 10 37 10C33.400 10 31 11.700 31 14.500C31 21 43.200 17.800 43.200 24.300C43.200 27.200 40.600 29 37 29C33.700 29 31.400 27.600 30.700 25'
SHAKE = 'M29 25.600Q30.600 22.900 32.300 25.200T35.600 25.200T38.900 25.200T42.200 25.200T45 24.600'
MORE = {
    'note': BUBBLE + halo(f'<g fill="#fff">{NOTE}</g>', 3) + f'<g fill="url(#ink)">{NOTE}</g>' + path('M43.500 22.500Q45.300 19.500 47.200 21.700T51 21', '#59617c', 1.9),
    'heart2': BUBBLE + f'<g transform="translate(31.500 21.800) scale(.780) translate(-37 -19.800)">{HEART}</g><g transform="translate(47.300 13.800) scale(.420) rotate(14) translate(-37 -19.800)">{HEART}</g>',
    'sweat': BUBBLE + halo('<path d="M37 .800C39.600 8 45.200 13 45.200 19.200C45.200 24 41.600 27.400 37 27.400S28.800 24 28.800 19.200C28.800 13 34.400 8 37 .800Z" fill="#fff"/>', 2.6) + drop(37, 14.8, 1.45),
    'aha': BUBBLE + path('M37 1.300V4M23.800 5.800L26 8M50.200 5.800L48 8M19.500 16.500H23M51 16.500H54.500', '#fff', 4.4) + path('M37 1.300V4M23.800 5.800L26 8M50.200 5.800L48 8M19.500 16.500H23M51 16.500H54.500', '#f39a1c', 2.2) + '<path d="M32.800 25C32.800 21.600 28.700 20.200 28.700 15.200C28.700 10.500 32.400 7 37 7S45.300 10.500 45.300 15.200C45.300 20.200 41.200 21.600 41.200 25Z" fill="url(#glow)" stroke="#8a5512" stroke-width="1.200" stroke-linejoin="round"/>' + path('M34.300 24.500V17.500L37 19.800L39.700 17.500V24.500', '#c9761b', 1.2) + '<path d="M33 25.300H41V29.200C41 30.700 39.500 31.800 37 31.800S33 30.700 33 29.200Z" fill="#8e9ab8" stroke="#3a4260" stroke-width="1.100" stroke-linejoin="round"/>' + path('M33.500 28.300H40.500', '#3a4260', 1),
    'steam': ''.join(f'<circle cx="{x}" cy="{y}" r="{r}" fill="#4d5670"/>' for x, y, r in ((26, 24, 9.2), (36, 17.5, 11.2), (47.5, 22.5, 10.2), (37, 27, 8.7))) + ''.join(f'<circle cx="{x}" cy="{y}" r="{r}" fill="url(#puff)"/>' for x, y, r in ((37, 27, 7.4), (26, 24, 7.9), (47.5, 22.5, 8.9), (36, 17.5, 9.9))) + path('M30 24.500C30.500 28 34.500 29.500 37.500 27.200M42 26C44 29 49 28.800 51 25.600M31.500 15C32.300 12.200 35 11 37.500 11.500', '#8f9ab4', 1.3) + path('M15 33.500L10.500 37M58.500 32L63.500 35.500', '#c3cbdc', 2.2),
    'money': BUBBLE + path(DOLLAR + 'M35 6.800V32.200M39 6.800V32.200', '#7a4a0c', 5.4) + path('M35 6.800V32.200M39 6.800V32.200', '#f3b93f', 2.2) + path(DOLLAR, '#7a4a0c', 5.4) + path(DOLLAR, 'url(#gold)', 3.2) + path('M32.900 14.300C33 12.700 34.400 11.700 36.400 11.500', '#fff8dc', 1),
    'dots': BUBBLE + ''.join(f'<circle cx="{x}" cy="19.800" r="3.200" fill="url(#ink)"/><circle cx="{x-.9}" cy="18.700" r=".8" fill="#aab4d2"/>' for x in (26.8, 37, 47.2)),
    'rock': BUBBLE + f'<rect x="25.800" y="9.500" width="22.600" height="20.500" rx="8" fill="{SKIN}" stroke="{SKIN_RIM}" stroke-width="1.300"/>' + ''.join(limb([f'M{x} 11.600V17.200'], 4.2, edge=.9) for x in (29.3, 34.5, 39.7, 44.9)) + limb(['M29.600 23.600H39.800'], 4.6, edge=1) + path('M42.500 27.300C44.500 26.600 45.800 25.300 46.300 23.400', '#e79f80', 1.2),
    'scissors': BUBBLE + halo('<path d="M34.200 19L29.600 5.600M39.800 19L45.400 5.600" stroke-width="9"/>', 9) + limb(['M34.200 19L29.600 5.600', 'M39.800 19L45.400 5.600'], 5) + f'<rect x="28.300" y="16.400" width="18.400" height="15" rx="6.500" fill="{SKIN}" stroke="{SKIN_RIM}" stroke-width="1.300"/><path d="M32.200 17.800L31.800 16M37 17.300L38 15.600M42 18L42.600 16" stroke="{SKIN}" stroke-width="4.400"/>' + limb(['M40.200 20.600V24.400'], 3.6, edge=.9) + limb(['M44.200 20.900V24'], 3.4, edge=.9) + limb(['M31 26.200L38.700 24.300'], 4, edge=1),
    'paper': BUBBLE + ''.join(halo(f'<path d="{d}"/>', 8.6) for d in ('M32 18L27.600 7.600M35.600 16L34.700 4.400M39.600 16L41.400 4.800M43 18.500L47.200 9M31.500 27L23 20.200',)) + limb(['M32 18L27.600 7.600', 'M35.600 16L34.700 4.400', 'M39.600 16L41.400 4.800', 'M43 18.500L47.200 9', 'M31.500 27L23 20.200'], 4.4) + f'<path d="M31 17H43.600C45.200 22 44 31 37.500 31C32.500 31 30 27 30 23Z" fill="{SKIN}"/>' + path('M44.700 18.600C45.700 24 43.500 31 37.500 31C34.300 31 32 29.500 30.600 27.600', SKIN_RIM, 1.2) + path('M33.800 23.500C36.500 21.700 39.500 21.700 41.700 23M35.200 27C37 25.500 39.500 25.300 41 25.800', '#e79f80', 1.1),
    'thanks': BUBBLE + '<circle cx="37" cy="18" r="11.800" fill="url(#head)" stroke="#8a5a2c" stroke-width="1.200"/>' + path('M29.700 16.600Q32 13.600 34.300 16.600M39.700 16.600Q42 13.600 44.300 16.600', LINE, 1.7) + '<g fill="#ff9c78" opacity=".8"><ellipse cx="29.800" cy="20.300" rx="2.200" ry="1.300"/><ellipse cx="44.200" cy="20.300" rx="2.200" ry="1.300"/></g>' + f'<path d="M37 19.500C35 21.500 33.300 25.500 32.500 30.500L37 32.300L41.500 30.500C40.700 25.500 39 21.500 37 19.500Z" fill="{SKIN}" stroke="{SKIN_RIM}" stroke-width="1.200" stroke-linejoin="round"/>' + path('M37 21V31.500', SKIN_RIM, 1),
    'dizzy': f'<g transform="translate(-6 2.500)">{BUBBLE}' + path('M27.600 13.400L32.600 18.600M32.600 13.400L27.600 18.600M41.400 13.400L46.400 18.600M46.400 13.400L41.400 18.600', LINE, 2.1) + path(SHAKE, LINE, 1.8) + '</g>' + drop(54.5, 7.5, .56, 38) + drop(60, 17.5, .56, 66) + drop(58.5, 28, .5, 98),
    'sorry': BUBBLE + '<path d="M37 7C44.500 7 48.300 12.300 48.300 19.200C48.300 26.200 43.800 30.600 37 30.600S25.700 26.200 25.700 19.200C25.700 12.300 29.500 7 37 7Z" fill="url(#head)" stroke="#8a5a2c" stroke-width="1.200"/>' + path('M30 12.300C31.300 10.600 33 9.700 34.800 9.500', '#fffbe6', 1.9) + path('M29.200 23.200Q31.200 25.700 33.300 23.700M40.700 23.700Q42.800 25.700 44.800 23.200', LINE, 1.7) + path('M35.600 27.600Q37 26.600 38.400 27.600', LINE, 1.3) + drop(50.5, 11, .62),
    'laugh': BUBBLE + BLUSH + arcs(15.3) + '<path d="M29.200 19.800H44.800C44.800 25.600 41.600 29.200 37 29.200S29.200 25.600 29.200 19.800Z" fill="#8e1c25" stroke="#4d1016" stroke-width="1.200" stroke-linejoin="round"/><path d="M30.200 20.500H43.800V22.300H30.200Z" fill="#fff"/><path d="M32.600 26.900C34 24.900 40 24.900 41.400 26.900C40.300 28 38.800 28.600 37 28.600S33.700 28 32.600 26.900Z" fill="#ff8a86"/>',
    'spray': ''.join(drop(x, y, .72, 48) for x, y in ((46, 7), (33, 12.5), (52, 17.5), (22, 20), (39.5, 23), (28, 31), (49, 31.5))),
    'bashful': BUBBLE + BLUSH + path('M26.500 15.200Q29.500 17.500 32.600 15.400M38.800 15.400Q41.800 17.500 44.800 15.200', LINE, 1.9) + path('M32.500 23.500H38.500', LINE, 1.8) + limb(['M52.500 31L50.500 24.500'], 7.5) + limb(['M49.500 24L46.500 18.500', 'M52.600 23L50.700 16.500'], 3.4) + f'<path d="M50.800 26L49.800 22.500L52.500 21.500L53.600 26Z" fill="{SKIN}"/>' + path('M44.300 12.200L42.800 10.200M47.700 11L47.200 8.700', '#59617c', 1.3),
    'thumb': BUBBLE + BLUSH.replace('cx="49"', 'cx="46"') + '<ellipse cx="28.600" cy="15.800" rx="2.300" ry="3.400" fill="#33191a"/><circle cx="29.400" cy="14.400" r="1" fill="#fff"/>' + path('M37 12.600L41.500 15.700L36.800 17.600', LINE, 1.9) + path('M27.500 22.800Q32.500 28.200 39 24.600', LINE, 1.9) + halo('<path d="M47.500 21.500L46.700 14.500M44.500 21H54V32.500H44.500Z"/>', 6) + limb(['M47.900 23L46.900 14.800'], 4.4) + f'<rect x="43.400" y="20.800" width="12.200" height="12.400" rx="4" fill="{SKIN}" stroke="{SKIN_RIM}" stroke-width="1.200"/><path d="M46 21.300L45.800 19.500H49.700L50 21.300Z" fill="{SKIN}"/>' + path('M49.800 23.900H54.300M49.500 27H54.700M49.800 30.100H54.200', SKIN_RIM, 1),
    'shock': f'<path d="{spikes(48.5, 18, (17, 13, 15.5), 8.5, 9, 12)}" fill="url(#burst)" stroke="#8c1a12" stroke-width="1.100" stroke-linejoin="round"/>' + f'<g transform="translate(-4.500 7) scale(.900)">{BUBBLE}<path d="M20.800 12.500C24.500 8.500 30 6.400 36 6.200L36 9.500C30 12 25 13.500 20.800 12.500Z" fill="#a9b8dc" opacity=".55"/><circle cx="30.300" cy="16" r="4.300" fill="#fff" stroke="{LINE}" stroke-width="1.500"/><circle cx="43.700" cy="16" r="4.300" fill="#fff" stroke="{LINE}" stroke-width="1.500"/><circle cx="30.300" cy="16" r="1.300" fill="{LINE}"/><circle cx="43.700" cy="16" r="1.300" fill="{LINE}"/><ellipse cx="37" cy="26.300" rx="4" ry="4.300" fill="#8e1c25" stroke="#4d1016" stroke-width="1.200"/></g>' + f'<g fill="#fff" stroke="#fff" stroke-width="3.600" stroke-linejoin="round">{bangs(44.500, 6.500, 17)}</g><g fill="url(#rage)" stroke="#6d0c14" stroke-width=".8" stroke-linejoin="round">{bangs(44.500, 6.500, 17)}</g>',
    'yes': '<path d="M33 30.500L37 38.500L41 30.500Z" fill="#ecdcd8" stroke="#7d5b58" stroke-width="1.300" stroke-linejoin="round"/><circle cx="37" cy="18" r="15.500" fill="url(#b)" stroke="#7d5b58" stroke-width="1.300"/><circle cx="37" cy="18" r="8.300" fill="none" stroke="#7a1420" stroke-width="5.800"/><circle cx="37" cy="18" r="8.300" fill="none" stroke="#ea4440" stroke-width="3.900"/>' + path('M30 14.200C31 12.200 32.700 10.900 34.800 10.300', '#ffb3a6', 1.2),
    'no': '<path d="M33 30.500L37 38.500L41 30.500Z" fill="#ecdcd8" stroke="#7d5b58" stroke-width="1.300" stroke-linejoin="round"/><circle cx="37" cy="18" r="15.500" fill="url(#b)" stroke="#7d5b58" stroke-width="1.300"/>' + path('M30.300 11.300L43.700 24.700M43.700 11.300L30.300 24.700', '#7a1420', 6.2) + path('M30.300 11.300L43.700 24.700M43.700 11.300L30.300 24.700', '#ea4440', 4.2) + path('M30.200 10.800L33.800 14.400', '#ffb3a6', 1.1),
    'go': f'<path d="{spikes(33, 20, (23, 17, 20.5, 18), 12.5, 11, 5)}" fill="url(#burst)" stroke="#8c1a12" stroke-width="1.200" stroke-linejoin="round"/>' + ''.join(path('M31 15.500A5 5 0 1 0 31 21.500M31.200 13.200V26C31.200 29.800 25 30.800 22.300 28', c, w) + f'<ellipse cx="40.500" cy="19.600" rx="4.600" ry="5.700" fill="none" stroke="{c}" stroke-width="{w}"/>' for c, w in (('#6d1520', 6.6), ('#fff3c9', 4.2))) + f'<g fill="#fff3c9" stroke="#6d1520" stroke-width="4" stroke-linejoin="round" paint-order="stroke">{bangs(50.500, 6.500, 22, 7.5, 2.3)}</g><g fill="url(#rage)">{bangs(50.500, 6.500, 22, 7.5, 2.3)}</g>',
    'cry': BUBBLE + '<path d="M27.800 16.500H32.800V30.700C31.100 31.400 28.800 30.700 27.800 30Z M41.200 16.500H46.200V30C45.200 30.700 42.900 31.400 41.200 32.500Z" fill="url(#water)" stroke="#2f7cc4" stroke-width=".9"/>' + path('M29.500 18.500V28M42.900 18.500V28', '#e9f8ff', 1.1) + path('M26 15.700H34.600M39.400 15.700H48', LINE, 2.2) + path('M34.600 26.300Q37 23.200 39.400 26.300', LINE, 1.8),
    'grin': BUBBLE + path('M25.500 11.500L33.500 15.300M48.500 11.500L40.500 15.300', LINE, 2.2) + '<path d="M27.300 14.700L33.200 17.500C31.500 19.700 28 18.900 27.300 14.700ZM46.700 14.700L40.800 17.500C42.500 19.700 46 18.900 46.700 14.700Z" fill="#b3161c"/><path d="M26.300 20.700C30.500 23.700 43.500 23.700 47.700 20.700C46.500 27 42.300 30 37 30S27.500 27 26.300 20.700Z" fill="#fff" stroke="#3a1f22" stroke-width="1.500" stroke-linejoin="round"/>' + path('M31.700 23.300L32.200 28M37 23.700V29.500M42.300 23.300L41.800 28M28.500 25.300C33 27 41 27 45.500 25.300', LINE, .9),
    'kiss': BUBBLE + BLUSH + path('M26.700 15.500Q29.900 18.300 33.100 15.500M38.500 15.500Q41.700 18.300 44.900 15.500', LINE, 1.9) + path('M35 20.300C38.300 19.600 38.900 23.200 36 23.400C39.400 23.500 38.800 27.600 35 26.800', '#8e1c25', 3) + path('M35 20.300C38.300 19.600 38.900 23.200 36 23.400C39.400 23.500 38.800 27.600 35 26.800', '#f0605c', 1.6) + f'<g transform="translate(51.500 10) rotate(14) scale(.440) translate(-37 -19.800)">{halo(HEART, 4)}{HEART}</g>',
}
ART = {
    'bang': BUBBLE + halo(f'<g fill="#fff">{BANG}</g>', 3.2) + f'<g fill="url(#ink)">{BANG}</g><path d="M35.500 3.800L36.100 13" stroke="#aab4d2" stroke-width="1.100" stroke-linecap="round" fill="none"/>',
    'question': BUBBLE + f'<g fill="none" stroke-linecap="round" stroke-linejoin="round"><path d="{HOOK}" stroke="#fff" stroke-width="8.600"/><path d="{HOOK}" stroke="#323a59" stroke-width="6.200"/><path d="{HOOK}" stroke="url(#steel)" stroke-width="4"/></g><circle cx="38.900" cy="27.500" r="3.100" fill="#323a59"/><circle cx="38.900" cy="27.500" r="2" fill="url(#steel)"/>',
    'heart': BUBBLE + HEART,
    'angry': BUBBLE + f'<g fill="none" stroke-linecap="round" stroke-linejoin="round"><g stroke="#6d0c14" stroke-width="4.200">{VEINS}</g><g stroke="#e8352f" stroke-width="2.400">{VEINS}</g></g>',
    'smile': BUBBLE + FACE,
    'help': f'<g stroke-linejoin="round"><g fill="#6d1520" stroke="#6d1520" stroke-width="7.600">{WORD}</g><g fill="#fff3c9" stroke="#fff3c9" stroke-width="5.200">{WORD}</g><g fill="url(#help)" stroke="#7a1420" stroke-width=".7">{WORD}</g></g>',
}
ART |= MORE
for name in ('shock', 'go'):  # the two that reach furthest, kept inside the cell
    ART[name] = f'<g transform="translate(37 20.3) scale(.92) translate(-37 -20.3)">{ART[name]}</g>'
# The game's emotion numbers (ET_*), in the emotion list's order.
KINDS = dict(zip(
    'bang question note heart heart2 sweat aha angry steam money dots rock scissors paper thanks dizzy sorry laugh spray bashful thumb smile shock yes no help go cry grin kiss'.split(),
    [0, 1, 2, 3, 14, 4, 5, 6, 7, 8, 9, 11, 10, 12, *range(15, 31)]))
# The motion: each emoji's drawing at `t`, 0 to 1 through a loop that ends where it starts.
FRAMES = 16
def wave(t, times=1, start=0.0): return math.sin(2 * math.pi * (t * times + start))
def hop(t, times=1): return abs(math.sin(math.pi * t * times))
def ease(t): return t * t * (3 - 2 * t)
def move(shape, x=0.0, y=0.0, turn=0.0, size=1.0, about=(37, 19.8), wide=1.0, tall=1.0, solid=1.0):
    """`shape` moved, turned and sized about a point."""
    cx, cy = about
    return (f'<g opacity="{solid:.3f}" transform="translate({cx + x:.3f} {cy + y:.3f}) rotate({turn:.3f}) '
            f'scale({size * wide:.4f} {size * tall:.4f}) translate({-cx} {-cy})">{shape}</g>')
def on_bubble(name): return ART[name].removeprefix(BUBBLE)
def cut(text, *marks):
    """`text` in pieces, each mark starting one."""
    pieces = []
    for mark in marks:
        before, found, after = text.partition(mark)
        assert found, mark
        pieces.append(before); text = found + after
    return [*pieces, text]
def fades(t, edge=.2): return max(0.0, min(1.0, t / edge, (1 - t) / edge))
def beat(t): return 1 + .15 * math.exp(-((t - .14) / .07) ** 2) + .1 * math.exp(-((t - .4) / .08) ** 2)

def note(t): return BUBBLE + move(cut(on_bubble('note'), '<path d="M43.500')[0], y=-1.6 * hop(t, 2) + .8, turn=9 * wave(t), about=(33, 22)) + move(cut(on_bubble('note'), '<path d="M43.500')[1], x=1.2 * wave(t, 2), y=1.2 * wave(t, 1, .25))
def heart2(t):
    big, small = cut(on_bubble('heart2'), '<g transform="translate(47.300')
    return BUBBLE + move(big, size=beat(t), about=(31.5, 21.8)) + move(small, size=beat((t + .5) % 1) ** 1.6, about=(47.3, 13.8))
def sweat(t):  # it swells at the top, then runs down
    fall = ease(max(0.0, t - .35) / .65)
    return BUBBLE + move(on_bubble('sweat'), y=-1.2 + 5.5 * fall, size=.72 + .28 * ease(min(1.0, t / .35)), tall=1 + .08 * wave(fall / 2), about=(37, 4), solid=min(1.0, t / .12, (1 - t) / .14))
def aha(t):
    edge, rays, bulb = cut(on_bubble('aha'), '<path d="M37 1.300V4M23.800 5.800L26 8M50.200 5.800L48 8M19.500 16.500H23M51 16.500H54.500" fill="none" stroke="#f39a1c"', '<path d="M32.800 25')
    lit = .5 + .5 * wave(t, 2)
    return BUBBLE + move(edge + rays, size=.9 + .1 * lit, about=(37, 16), solid=.25 + .75 * lit) + move(bulb, size=.96 + .06 * lit, about=(37, 30))
def steam(t):
    cloud, streaks = cut(ART['steam'], '<path d="M15 33.500')
    return move(streaks, wide=.8 + .22 * t, about=(37, 33), solid=fades(t)) + move(cloud, y=-1.5 * hop(t), wide=1 + .05 * wave(t), tall=1 - .05 * wave(t), about=(37, 35))
def money(t):  # a coin's spin, never seen from behind
    turn = math.cos(2 * math.pi * t)
    return BUBBLE + move(on_bubble('money'), wide=max(.12, abs(turn)), y=-.8 * hop(t, 2))
def dots(t):  # one by one, then all go
    out = BUBBLE
    for place, x in enumerate((26.8, 37, 47.2)):
        age = (t - .06 - place * .22) / .12
        if age > 0:
            size = min(1.0, age) * (1 + .25 * math.sin(math.pi * min(1.0, age / 1.6)))
            out += move(f'<circle cx="{x}" cy="19.800" r="3.200" fill="url(#ink)"/><circle cx="{x-.9}" cy="18.700" r=".8" fill="#aab4d2"/>', size=size, about=(x, 19.8), solid=min(1.0, (1 - t) / .1))
    return out
def scissors(t):
    shut = 3.4 * (.5 - .5 * math.cos(4 * math.pi * t))
    fingers = on_bubble('scissors').replace('29.600 5.600', f'{29.6 + shut:.2f} 5.600').replace('45.400 5.600', f'{45.4 - shut:.2f} 5.600')
    return BUBBLE + move(fingers, turn=3 * wave(t), about=(37, 30))
def dizzy(t):
    first = drop(54.5, 7.5, .56, 38)
    face, _ = cut(ART['dizzy'], first)
    out = move(face, x=.9 * wave(t, 2), turn=3 * wave(t), about=(31, 34))
    for place, (x, y, turn, dx, dy) in enumerate(((53, 10, 38, 4, -4.5), (56.5, 18.8, 66, 6, -2.5), (55.5, 27.5, 98, 6, 1))):
        age = (t + place / 3) % 1
        out += move(drop(x + dx * age, y + dy * age, .54, turn), solid=fades(age))
    return move(out, size=.94, about=(37, 18))
def sorry(t):
    bead = drop(50.5, 11, .62)
    head = on_bubble('sorry').replace(bead, '')
    down = ease(min(1.0, hop(t) * 1.4))
    return BUBBLE + move(head, y=1.3 * down, turn=0, tall=1 - .1 * down, about=(37, 31)) + move(bead, y=-1.5 + 6 * t, solid=fades(t))
def laugh(t):
    return BUBBLE + move(on_bubble('laugh'), y=.6 - 2 * hop(t, 4), tall=1 + .05 * wave(t, 4), about=(37, 24))
def spray(t):
    out = ''
    for place, (x, y) in enumerate(((46, 7), (33, 12.5), (52, 17.5), (22, 20), (39.5, 23), (28, 31), (49, 31.5))):
        age = (t + place * .37) % 1
        out += move(drop(x + 5 - 10 * age, y - 4 + 8 * age, .72, 48), solid=fades(age, .25))
    return out
def bashful(t):
    face, hand = cut(on_bubble('bashful'), limb(['M52.500 31L50.500 24.500'], 7.5))
    return BUBBLE + move(face, x=.5 * wave(t)) + move(hand, x=.9 * wave(t, 3), y=-.7 * hop(t, 3), turn=7 * wave(t, 3), about=(51.5, 31))
def thumb(t):
    face, hand = cut(on_bubble('thumb'), '<g stroke="#fff" stroke-width="6"')
    push = math.exp(-((t - .22) / .1) ** 2) + .6 * math.exp(-((t - .55) / .1) ** 2)
    return BUBBLE + move(face, y=-.5 * push) + move(hand, y=-2.4 * push, turn=-7 * push, size=1 + .07 * push, about=(50, 30))
def smile(t):  # a sway and a blink
    blush, eyes, mouth = cut(on_bubble('smile'), '<g fill="#33191a">', '<path d="M31.800 23.200')
    lid = 1 - .9 * math.exp(-((t - .62) / .055) ** 2)
    return BUBBLE + move(blush + move(eyes, tall=lid, about=(37, 17.2)) + mouth, y=.5 * wave(t), turn=4 * wave(t), about=(37, 26))
def shock(t):
    burst, face, marks = cut(MORE['shock'], '<g transform="translate(-4.500 7)', '<g fill="#fff" stroke="#fff"')
    whole = move(burst, size=.93 + .07 * wave(t, 4), turn=4 * wave(t, 2), about=(48.5, 18)) + move(face, x=.8 * wave(t, 8, .13)) + move(marks, y=-.8 * hop(t, 4), size=1 + .05 * wave(t, 4), about=(48.5, 24))
    return move(whole, size=.92, about=(37, 20.3))
def go(t):
    burst, word, marks = cut(MORE['go'], '<path d="M31 15.5', '<g fill="#fff3c9" stroke="#6d1520" stroke-width="4"')
    whole = move(burst, size=.92 + .06 * wave(t, 4), turn=5 * wave(t, 2), about=(33, 20)) + move(word, size=1 + .06 * wave(t, 2), turn=-3 * wave(t, 2), about=(33, 20)) + move(marks, y=-1.2 * hop(t, 4), turn=3 * wave(t, 4), about=(56, 28))
    return move(whole, size=.92, about=(37, 20.3))
def cry(t):
    shine = path('M29.500 18.500V28M42.900 18.500V28', '#e9f8ff', 1.1)
    assert shine in ART['cry']
    streams = on_bubble('cry').replace(shine, path('M29.500 18V29M42.900 18V29', '#e9f8ff', 1.3, f'stroke-dasharray="2.600 3.400" stroke-dashoffset="{-12 * t:.2f}"'))
    tears = ''.join(move(drop(x, 30.5 + 6.5 * age, .36), solid=fades(age)) for x, age in ((30.3, t), (30.3, (t + .5) % 1)))
    return BUBBLE + move(streams, x=.35 * wave(t, 4)) + tears
def grin(t):
    brows, rest = cut(on_bubble('grin'), '<path d="M27.300 14.700')
    return BUBBLE + move(move(brows, y=-1.1 * hop(t, 2)) + rest, y=.5 - 1.3 * hop(t, 4), size=1 + .02 * wave(t, 2))
def kiss(t):  # the heart leaves the lips and floats up
    face, lips, flown = cut(on_bubble('kiss'), '<path d="M35 20.300', '<g transform="translate(51.500 10)')
    blow = math.exp(-((t - .1) / .09) ** 2)
    way = ease(min(1.0, max(0.0, t - .08) / .5))
    return BUBBLE + face + move(lips, size=1 + .3 * blow, about=(36.5, 23.5)) + move(flown, x=-11 * (1 - way) + .6 * wave(t, 2), y=12 * (1 - way), size=.35 + .65 * way, about=(51.5, 10), solid=max(0.0, min(1.0, (t - .06) / .1, (1 - t) / .12)))
MOVES = {
    'bang': lambda t: BUBBLE + move(on_bubble('bang'), y=-.6 * hop(t, 2), wide=1 - .05 * wave(t, 2), tall=.93 + .07 * wave(t, 2), about=(37, 29.5)),
    'question': lambda t: BUBBLE + move(on_bubble('question'), turn=9 * wave(t), size=.96, about=(38.9, 28)),
    'heart': lambda t: BUBBLE + move(on_bubble('heart'), size=.94 * beat(t)),
    'angry': lambda t: BUBBLE + move(on_bubble('angry'), x=.5 * wave(t, 8, .13), size=.96 + .1 * hop(t, 2)),
    'rock': lambda t: BUBBLE + move(on_bubble('rock'), y=1 - 3 * hop(t, 2), turn=-5 * hop(t, 2), about=(37, 30)),
    'paper': lambda t: BUBBLE + move(on_bubble('paper'), turn=8 * wave(t, 2), size=.95, about=(37, 31)),
    'thanks': lambda t: BUBBLE + move(on_bubble('thanks'), y=.8 * ease(hop(t)), tall=1 - .09 * ease(hop(t)), about=(37, 31.5)),
    'yes': lambda t: move(ART['yes'], y=-1 * hop(t, 2), size=.95 + .05 * wave(t, 2), about=(37, 38)),
    'no': lambda t: move(ART['no'], turn=8 * wave(t, 2), size=.97, about=(37, 38)),
    'help': lambda t: move(ART['help'], turn=3 * wave(t, 2), size=.93 + .04 * wave(t, 2, .25), about=(37, 20.3)),
    **{shape.__name__: shape for shape in (note, heart2, sweat, aha, steam, money, dots, scissors, dizzy, sorry, laugh, spray, bashful, thumb, smile, shock, go, cry, grin, kiss)},
}
def svg(art, place, x, y, scale):
    """A drawing in its cell of a sheet, its gradients under ids of their own."""
    whole = f'{DEFS}<g transform="translate(37 21.500) scale(.930) translate(-37 -20.300)">{art}</g>'
    whole = re.sub(r'url\(#(\w+)\)', rf'url(#\1-{place})', re.sub(r'id="(\w+)"', rf'id="\1-{place}"', whole))
    return f'<svg viewBox="0 0 74 42" style="position:absolute;left:{x * 74 * scale}px;top:{y * 42 * scale}px" width="{74 * scale}" height="{42 * scale}">{whole}</svg>'
def shoot(chromium, cells, size, out):
    with tempfile.NamedTemporaryFile('w', suffix='.html') as page:
        page.write('<style>body{margin:0}</style>' + ''.join(cells)); page.flush()
        subprocess.run([chromium, '--headless', '--no-sandbox', '--hide-scrollbars', '--default-background-color=00000000',
                        f'--window-size={size[0]},{size[1]}', f'--screenshot={out}', f'file://{page.name}'], check=True)
if __name__ == '__main__':
    assert MOVES.keys() == KINDS.keys()
    out = pathlib.Path(sys.argv[2] if len(sys.argv) > 2 else pathlib.Path(__file__).parents[2] / 'assets').resolve()
    shoot(sys.argv[1], [svg(ART[name], i, i % 5, i // 5, 4) for i, name in enumerate(KINDS)], (5 * 296, (len(KINDS) + 4) // 5 * 168), out / 'emoji.png')
    shoot(sys.argv[1], [svg(MOVES[name](n / FRAMES), i * FRAMES + n, n, i, 2) for i, name in enumerate(KINDS) for n in range(FRAMES)],
          (FRAMES * 148, len(KINDS) * 84), out / 'emoji_moves.png')
