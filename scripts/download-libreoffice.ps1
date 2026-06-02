<#
.SYNOPSIS
    下载并准备 LibreOffice Portable，用于随 PdfToolbox 打包分发。

.DESCRIPTION
    此脚本从 LibreOffice 官方源下载 Portable 版本，
    提取核心程序文件到 src-tauri/libreoffice/ 目录，
    构建时 tauri.conf.json 会将其作为资源打包进安装包。

    使用方法:
    .\download-libreoffice.ps1 [-Version "25.2.3"]

    参数:
        -Version    LibreOffice 版本号（默认读取目录名或提示输入）
#>

param(
    [string]$Version = ""
)

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$ProjectDir = Split-Path -Parent $ScriptDir
$LibreDir = Join-Path $ProjectDir "src-tauri\libreoffice"
$SofficeExe = Join-Path $LibreDir "program\soffice.exe"

Write-Host "=== PdfToolbox LibreOffice Portable 下载脚本 ===" -ForegroundColor Cyan
Write-Host ""

# 如果已经存在，询问是否重新下载
if (Test-Path $SofficeExe) {
    Write-Host "检测到已有 LibreOffice 便携版:" -ForegroundColor Green
    Write-Host "  $SofficeExe" -ForegroundColor Gray
    $yn = Read-Host "是否重新下载? (y/N)"
    if ($yn -ne "y" -and $yn -ne "Y") {
        Write-Host "跳过下载，使用现有文件。" -ForegroundColor Yellow
        exit 0
    }
}

# 获取版本号
if (-not $Version) {
    # 尝试从目录名推断
    $existing = Get-ChildItem $LibreDir -Filter "*.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
    $Version = Read-Host "请输入 LibreOffice 版本号 (如 25.2.3)"
}

# 清理旧文件
if (Test-Path $LibreDir) {
    Write-Host "清理旧目录..." -ForegroundColor Yellow
    Remove-Item -Recurse -Force "$LibreDir\*" -ErrorAction SilentlyContinue
}

# 下载 URL (win64 多语言版)
$DownloadUrl = "https://download.documentfoundation.org/libreoffice/portable/${Version}/LibreOfficePortable_${Version}_win64_MultilingualNormal.paf.exe"
$DownloadPath = "$env:TEMP\LibreOfficePortable_${Version}.exe"

Write-Host "下载 LibreOffice Portable ${Version} (64位) ..." -ForegroundColor Yellow
Write-Host "  URL: $DownloadUrl" -ForegroundColor Gray
Write-Host "  保存到: $DownloadPath" -ForegroundColor Gray
Write-Host "  文件较大 (~600MB)，请耐心等待..." -ForegroundColor Gray
Write-Host ""

try {
    $ProgressPreference = 'Continue'
    Invoke-WebRequest -Uri $DownloadUrl -OutFile $DownloadPath -UseBasicParsing
} catch {
    Write-Host "下载失败: $_" -ForegroundColor Red
    Write-Host "请手动下载后重试:" -ForegroundColor Yellow
    Write-Host "  $DownloadUrl" -ForegroundColor Gray
    Write-Host "下载完成后，使用 7-Zip 解压并手动复制 LibreOfficePortable\App\LibreOffice64\ 到:" -ForegroundColor Yellow
    Write-Host "  $LibreDir" -ForegroundColor Gray
    exit 1
}

Write-Host "下载完成，正在提取..." -ForegroundColor Green

# 尝试用 7-Zip 提取 PAF 安装包
$tempExtract = "$env:TEMP\LibreOffice_extract_$([System.IO.Path]::GetRandomFileName())"
try {
    # 先尝试 7z（系统安装版）
    $found7z = $false
    $sevenZipPaths = @(
        "${env:ProgramFiles}\7-Zip\7z.exe",
        "${env:ProgramFiles(x86)}\7-Zip\7z.exe",
        "$env:LOCALAPPDATA\Programs\7-Zip\7z.exe"
    )

    foreach ($sz in $sevenZipPaths) {
        if (Test-Path $sz) {
            Write-Host "使用 7-Zip 提取: $sz" -ForegroundColor Gray
            & $sz x "$DownloadPath" -o"$tempExtract" -y -bso0 2>&1 | Out-Null
            $found7z = $true
            break
        }
    }

    if (-not $found7z) {
        # 尝试用 tar（Windows 10+ 内置）或 Expand-Archive
        Write-Host "未找到 7-Zip，尝试使用 tar..." -ForegroundColor Yellow
        tar -xf "$DownloadPath" -C "$tempExtract" 2>$null
        if (-not (Test-Path "$tempExtract\LibreOfficePortable")) {
            # PAF 是 NSIS 安装包，需要提取
            Write-Host "普通提取失败，尝试静默安装提取..." -ForegroundColor Yellow
            # 静默执行 PAF 安装器到临时目录
            Start-Process -FilePath $DownloadPath -ArgumentList "-d`"$tempExtract`" -y" -Wait -NoNewWindow
        }
    }

    # 查找提取后的 LibreOffice 程序目录
    $loSource = $null
    $possiblePaths = @(
        "$tempExtract\LibreOfficePortable\App\LibreOffice64",
        "$tempExtract\LibreOfficePortable\App\LibreOffice",
        "$tempExtract\App\LibreOffice64",
        "$tempExtract\App\LibreOffice"
    )
    foreach ($p in $possiblePaths) {
        if (Test-Path "$p\program\soffice.exe") {
            $loSource = $p
            break
        }
    }

    if (-not $loSource) {
        throw "无法在提取目录中找到 LibreOffice 程序文件"
    }

    Write-Host "正在复制程序文件到 $LibreDir ..." -ForegroundColor Yellow
    # 创建目标目录并复制
    New-Item -ItemType Directory -Force -Path $LibreDir | Out-Null
    Copy-Item -Path "$loSource\*" -Destination $LibreDir -Recurse -Force

    Write-Host ""
    Write-Host "✓ LibreOffice Portable ${Version} 已就绪!" -ForegroundColor Green
    Write-Host "  位置: $SofficeExe" -ForegroundColor Gray

    # 验证
    if (Test-Path $SofficeExe) {
        $size = (Get-Item $LibreDir).Length
        Write-Host "  大小: $([math]::Round((Get-ChildItem $LibreDir -Recurse | Measure-Object Length -Sum).Sum / 1MB, 1)) MB" -ForegroundColor Gray
    } else {
        Write-Host "⚠ soffice.exe 未找到，可能目录结构不完整" -ForegroundColor Yellow
    }
} catch {
    Write-Host "提取失败: $_" -ForegroundColor Red
    Write-Host "请手动操作:" -ForegroundColor Yellow
    Write-Host "1. 下载 $DownloadUrl" -ForegroundColor Gray
    Write-Host "2. 使用 7-Zip 解压" -ForegroundColor Gray
    Write-Host "3. 复制 LibreOfficePortable\App\LibreOffice64\ 全部内容到:" -ForegroundColor Gray
    Write-Host "   $LibreDir" -ForegroundColor Gray
    exit 1
} finally {
    # 清理临时文件
    if (Test-Path $tempExtract) { Remove-Item -Recurse -Force "$tempExtract" -ErrorAction SilentlyContinue }
    if (Test-Path $DownloadPath) { Remove-Item -Force "$DownloadPath" -ErrorAction SilentlyContinue }
}
