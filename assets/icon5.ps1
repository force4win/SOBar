# icon5: convert the master PNG to a multi-resolution Windows icon.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$source = [Drawing.Image]::FromFile("$PSScriptRoot/icon5.png")
$stream = [IO.MemoryStream]::new()
$writer = [IO.BinaryWriter]::new($stream)
$sizes = 16,20,24,32,40,48,64,128,256
try {
    $writer.Write([uint16]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]$sizes.Count)
    $offset = 6 + 16 * $sizes.Count
    foreach ($size in $sizes) {
        $bmp = [Drawing.Bitmap]::new($size,$size)
        $g = [Drawing.Graphics]::FromImage($bmp)
        $png = [IO.MemoryStream]::new()
        try {
            $g.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            $g.PixelOffsetMode = [Drawing.Drawing2D.PixelOffsetMode]::HighQuality
            $g.DrawImage($source,0,0,$size,$size)
            $bmp.Save($png,[Drawing.Imaging.ImageFormat]::Png)
            $writer.Write([byte]($size % 256))
            $writer.Write([byte]($size % 256))
            $writer.Write([uint16]0)
            $writer.Write([uint16]1)
            $writer.Write([uint16]32)
            $writer.Write([uint32]$png.Length)
            $writer.Write([uint32]$offset)
            $next = $stream.Position
            $stream.Position = $offset
            $writer.Write($png.ToArray())
            $offset = $stream.Position
            $stream.Position = $next
        } finally { $png.Dispose(); $g.Dispose(); $bmp.Dispose() }
    }
    [IO.File]::WriteAllBytes("$PSScriptRoot/icon5.ico",$stream.ToArray())
} finally { $writer.Dispose(); $stream.Dispose(); $source.Dispose() }
