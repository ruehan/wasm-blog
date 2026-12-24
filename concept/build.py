"""Build the isolated concept. Needs Zig 0.14.x, freetype-py, and Pretendard 1.3.9."""
import pathlib, re, sys, tempfile, subprocess, base64, os
import freetype

here = pathlib.Path(__file__).parent.resolve()
os.chdir(here)
fonts = pathlib.Path(sys.argv[1]).resolve() # absolute path to dist/web/static/woff
src = '\n'.join(p.read_text() for p in sorted(here.glob('*.[ch]')))
spec = [('SM', 'SemiBold', 13), ('UI', 'Bold', 15), ('BODY', 'Regular', 17),
        ('HD', 'Bold', 27), ('NARROW', 'Bold', 22), ('BRAND', 'ExtraBold', 18)]
records, masks, sizes = [], bytearray(), []
for family, (name, weight, size) in enumerate(spec):
    face = freetype.Face(str(fonts / f'Pretendard-{weight}.woff'))
    face.set_pixel_sizes(0, size * 2)
    strings = re.findall(r'\bT\(' + name + r',\s*"([^"]*)"\)', src)
    if name in ('SM', 'NARROW', 'UI', 'BRAND'):
        strings += re.findall(r'\bT\(HD,\s*"([^"]*)"\)', src)
    strings.append('0123456789.: /·-')
    sizes.append(size)
    for char in sorted(set(''.join(strings) + ' ')):
        assert face.get_char_index(ord(char)), char
        face.load_char(char, freetype.FT_LOAD_RENDER | freetype.FT_LOAD_NO_HINTING)
        g = face.glyph
        b = g.bitmap
        pixels = list(b.buffer)
        records.append((family * 65536 + ord(char), len(masks), b.width, b.rows,
                        g.bitmap_left, g.bitmap_top, (g.advance.x + 32)//64))
        if len(pixels) % 2:
            pixels.append(0)
        masks.extend((a & 240) | (b >> 4) for a, b in zip(pixels[::2], pixels[1::2]))
with tempfile.TemporaryDirectory() as work:
    path = pathlib.Path(work)
    with (path/'atlas.h').open('w') as f:
        print('static const int sizes[] = {' + ','.join(map(str,sizes)) + '};',file=f)
        print('static const Glyph glyphs[] = {',file=f)
        for row in records:
            print('{' + ','.join(map(str,row)) + '},',file=f)
        print('};\nstatic const unsigned char masks[] = {',file=f)
        for start in range(0, len(masks), 96):
            print(','.join(map(str,masks[start:start+96])) + ',', file=f)
        print('};',file=f)
    wasm = path/'desktop.wasm'
    subprocess.run([os.environ.get('ZIG','zig'),'cc','-target','wasm32-freestanding',
                    '-O2','-fno-builtin','-Wall','-Wextra','-Werror','-nostdlib',
                    '-Wl,--no-entry','-Wl,--strip-all','-I',work,'desktop.c','-o',wasm],check=True)
    data = base64.b64encode(wasm.read_bytes()).decode('ascii')
    page = pathlib.Path('galpi-os.html')
    output, count = re.subn(r'const binary = "[A-Za-z0-9+/=]*";',
                            'const binary = "'+data+'";',page.read_text())
    assert count == 1 and len(output.encode()) < 1000000
    page.write_text(output)
    print(len(records),'glyphs;', wasm.stat().st_size, 'bytes of Wasm')
