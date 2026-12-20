"""Assemble four raw font-comparison runs at native pixel size."""
import argparse
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path, help='Directory containing the four probe result folders')
    parser.add_argument('output', type=Path, help='Destination PNG')
    parser.add_argument('--platform', default='Android API 35', help='Platform label for the system-font row')
    parser.add_argument('--label-font', default='/System/Library/Fonts/Supplemental/Arial.ttf')
    args = parser.parse_args()
    faces = [('default', f'{args.platform} default'), ('stix', 'STIX Two Math'),
             ('latin-modern', 'Latin Modern Math'), ('noto', 'Noto Sans Math')]
    examples = [('quadratic', 'Quadratic · 56 px'), ('nested', 'Nested · 36 px'),
                ('large-operator', 'Large operator · 56 px')]
    label_width, cell_width, row_height, header_height = 460, 680, 300, 84
    image = Image.new('RGB', (label_width + cell_width * len(examples), header_height + row_height * len(faces)), 'white')
    draw = ImageDraw.Draw(image)
    font = ImageFont.truetype(args.label_font, 28)
    for column, (_, label) in enumerate(examples):
        draw.text((label_width + column * cell_width + 24, 26), label, font=font, fill='#262626')
    for row, (face, label) in enumerate(faces):
        top = header_height + row * row_height
        draw.line((0, top, image.width, top), fill='#dedede', width=1)
        draw.text((24, top + 36), label, font=font, fill='#262626')
        for column, (example, _) in enumerate(examples):
            with Image.open(args.directory / face / f'{example}.png') as source:
                if source.width > cell_width or source.height > row_height:
                    raise ValueError(f'{face}/{example} exceeds its canvas')
                x = label_width + column * cell_width + (cell_width - source.width) // 2
                y = top + (row_height - source.height) // 2
                image.paste(source, (x, y))
    image.save(args.output, optimize=True)


if __name__ == '__main__':
    main()
