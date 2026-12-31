#!/bin/sh
# Makes the showcase's sample animations and video: plain colours and a tone, nothing from anyone
# else. The files are committed. Run it only to change them. Needs ffmpeg with x264, and ImageMagick.
set -eu
cd "$(dirname "$0")"

# Four frames of one colour, 0.15 s each, for ever.
magick -delay 15 -size 128x128 xc:'#ff0000' xc:'#00ff00' xc:'#0000ff' xc:'#ffff00' -loop 0 anim_colors.gif
magick -delay 15 -size 128x128 xc:'#00ffff' xc:'#ff00ff' xc:'#ff8000' xc:'#8000ff' -loop 0 \
    -define webp:lossless=true anim_colors.webp

# Red, green, blue and yellow, half a second each at 30 frames a second, with a tone of 440 Hz.
color() { echo "color=c=$1:s=320x240:r=30:d=0.5,format=rgb24"; }
ffmpeg -y -loglevel error \
    -f lavfi -i "$(color 0xff0000)" -f lavfi -i "$(color 0x00ff00)" \
    -f lavfi -i "$(color 0x0000ff)" -f lavfi -i "$(color 0xffff00)" \
    -f lavfi -i "sine=frequency=440:sample_rate=44100:duration=2" \
    -filter_complex "[0][1][2][3]concat=n=4,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv[v]" \
    -map "[v]" -map 4:a -c:v libx264 -profile:v baseline -level 3.0 \
    -c:a aac -b:a 64k -ac 1 -t 2 -movflags +faststart \
    colors_30fps_h264.mp4
