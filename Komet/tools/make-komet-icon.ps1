$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$assets = Join-Path $PSScriptRoot '../native/assets'
$logo = [Drawing.Image]::FromFile((Join-Path $assets 'komet.png'))
$sizes = 16, 20, 24, 32, 40, 48, 64, 96, 128, 256
$frames = @{}
try {
    foreach ($size in $sizes) {
        $bitmap = [Drawing.Bitmap]::new($size, $size, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
        $graphics = [Drawing.Graphics]::FromImage($bitmap)
        $png = [IO.MemoryStream]::new()
        try {
            $graphics.CompositingMode = 'SourceCopy'
            $graphics.InterpolationMode = 'HighQualityBicubic'
            $graphics.DrawImage($logo, 0, 0, $size, $size)
            $bitmap.Save($png, [Drawing.Imaging.ImageFormat]::Png)
            $frames[$size] = $png.ToArray()
        } finally {
            $png.Dispose()
            $graphics.Dispose()
            $bitmap.Dispose()
        }
    }
} finally {
    $logo.Dispose()
}

$stream = [IO.File]::Create((Join-Path $assets 'komet.ico'))
$writer = [IO.BinaryWriter]::new($stream)
try {
    $writer.Write([uint16]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]$sizes.Count)
    $offset = 6 + 16 * $sizes.Count
    foreach ($size in $sizes) {
        $dimension = [byte]($size % 256)
        $writer.Write($dimension)
        $writer.Write($dimension)
        $writer.Write([uint16]0)
        $writer.Write([uint16]1)
        $writer.Write([uint16]32)
        $writer.Write([uint32]$frames[$size].Length)
        $writer.Write([uint32]$offset)
        $offset += $frames[$size].Length
    }
    foreach ($size in $sizes) {
        $writer.Write([byte[]]$frames[$size])
    }
} finally {
    $writer.Dispose()
}
