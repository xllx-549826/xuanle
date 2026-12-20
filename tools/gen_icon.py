# 生成 Xuanle 应用图标（1024x1024 PNG）
# 用法：pip install pillow && python tools/gen_icon.py && npx tauri icon app-icon.png

from PIL import Image, ImageDraw

SIZE = 1024

img = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))

# 紫 → 青 渐变背景（圆角方块）
grad = Image.new("RGBA", (SIZE, SIZE))
g = ImageDraw.Draw(grad)
for y in range(SIZE):
    t = y / SIZE
    r = int(124 + (54 - 124) * t)
    gg = int(108 + (209 - 108) * t)
    b = int(255 + (220 - 255) * t)
    g.line([(0, y), (SIZE, y)], fill=(r, gg, b, 255))

mask = Image.new("L", (SIZE, SIZE), 0)
md = ImageDraw.Draw(mask)
md.rounded_rectangle([40, 40, 984, 984], radius=220, fill=255)
img.paste(grad, (0, 0), mask)

d = ImageDraw.Draw(img)

# 白色剪切板板体
d.rounded_rectangle([300, 240, 724, 784], radius=48, fill=(255, 255, 255, 235))
# 顶部夹子
d.rounded_rectangle([412, 160, 612, 300], radius=40, fill=(255, 255, 255, 235))
# 板内紫色线条（代表文字）
d.line([(380, 380), (644, 380)], fill=(124, 108, 255, 255), width=28)
d.line([(380, 470), (644, 470)], fill=(124, 108, 255, 255), width=28)
d.line([(380, 560), (520, 560)], fill=(124, 108, 255, 255), width=28)

img.save("app-icon.png")
print("已生成 app-icon.png")
