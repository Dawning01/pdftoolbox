import React, { useState, useEffect } from 'react';
import { getDocument, GlobalWorkerOptions } from 'pdfjs-dist';
import { motion, AnimatePresence } from 'motion/react';
import {
  ArrowLeft,
  Upload,
  FileText,
  X,
  Download,
  CheckCircle2,
  Settings2,
  ShieldCheck,
  Layers,
  Scissors,
  Shrink,
  ShieldHalf,
  Lock,
  Replace,
  FolderOpen,
  Save,
  Crop,
  StretchHorizontal,
  Edit3,
  RotateCw,
  RotateCcw,
  Rotate3D,
  Trash2,
  FileUp,
  LayoutGrid,
  ListOrdered,
  Unlock,
  FileImage,
  Info,
  QrCode,
  Bookmark,
  BookOpenCheck,
  EyeOff,
  Grid3X3,
  MessageSquareText,
  Key,
  SplitSquareHorizontal,
  Terminal,
  HeartPulse,
  Globe,
  Signature,
} from 'lucide-react';
import { Tool } from './types';
import { invoke } from '@tauri-apps/api/core';
import { open as dialogOpen, save as dialogSave } from '@tauri-apps/plugin-dialog';
import PdfPreview from './PdfPreview';

interface ToolDetailViewProps {
  tool: Tool;
  onBack: () => void;
  iconMap: Record<string, React.ElementType>;
}

// ─── Command Mapping ───

interface CmdConfig {
  cmd: string;
  multiple?: boolean;  // accepts multiple files
  getArgs: (files: string[], ui: Record<string, any>) => Record<string, any>;
}

const CMD_MAP: Record<string, CmdConfig> = {
  merge: {
    cmd: 'merge_pdfs',
    multiple: true,
    getArgs: (files) => ({ files }),
  },
  split: {
    cmd: 'merge_pdfs', // placeholder, handled directly in handleProcess
    getArgs: () => ({}),
  },
  compress: {
    cmd: 'compress_pdf',
    getArgs: (files, ui) => ({ file: files[0], level: ui.level || 2 }),
  },
  rotate: {
    cmd: 'rotate_pages',
    getArgs: (files, ui) => ({ file: files[0], pages: ui.pages || 'all', angle: ui.angle || 90 }),
  },
  delete: {
    cmd: 'delete_pages',
    getArgs: (files, ui) => ({ file: files[0], pages: ui.pages || '1' }),
  },
  'extract-pages': {
    cmd: 'extract_pages',
    getArgs: (files, ui) => ({ file: files[0], pages: ui.pages || '1' }),
  },
  reorder: {
    cmd: 'reorder_pages',
    getArgs: (files, ui) => ({ file: files[0], new_order: ui.newOrder || [1] }),
  },
  watermark: {
    cmd: 'add_watermark',
    getArgs: (files, ui) => ({
      file: files[0],
      text: ui.watermarkText || 'WATERMARK',
      opacity: ui.opacity ?? 0.3,
      angle: ui.angle ?? 45,
    }),
  },
  'page-num': {
    cmd: 'add_page_numbers',
    getArgs: (files, ui) => ({
      file: files[0],
      position: ui.position || 'bottom-center',
      start_num: ui.startNum || 1,
    }),
  },
  'pdf-to-text': {
    cmd: 'pdf_to_text',
    getArgs: (files) => ({ file: files[0] }),
  },
  'img-to-pdf': {
    cmd: 'images_to_pdf',
    multiple: true,
    getArgs: (files) => ({ files }),
  },
  'pdf-to-img': {
    cmd: 'pdf_to_images',
    getArgs: (files, ui) => ({ file: files[0], format: ui.format || 'png' }),
  },
  'heic-to-jpg': {
    cmd: 'heic_to_jpg',
    getArgs: (files) => ({ file: files[0] }),
  },
  'webp-to-jpg': {
    cmd: 'webp_to_jpg',
    getArgs: (files) => ({ file: files[0] }),
  },
  'img-extract': {
    cmd: 'extract_images',
    getArgs: (files) => ({ file: files[0] }),
  },
  'meta-edit': {
    cmd: 'set_pdf_info',
    getArgs: (files, ui) => ({ file: files[0], metadata: ui.metadata || {} }),
  },
  'meta-remove': {
    cmd: 'set_pdf_info',
    getArgs: (files) => ({ file: files[0], metadata: { Title: '', Author: '', Subject: '' } }),
  },
  crop: {
    cmd: 'crop_pdf',
    getArgs: (files, ui) => ({
      file: files[0],
      x: ui.x || 0,
      y: ui.y || 0,
      width: ui.width || 595,
      height: ui.height || 842,
    }),
  },
  resize: {
    cmd: 'resize_pdf',
    getArgs: (files, ui) => ({
      file: files[0],
      width: ui.width || 595,
      height: ui.height || 842,
    }),
  },
  flatten: {
    cmd: 'flatten_pdf',
    getArgs: (files) => ({ file: files[0] }),
  },
  protect: {
    cmd: 'protect_pdf',
    getArgs: (files, ui) => ({ file: files[0], password: ui.password || '' }),
  },
  unlock: {
    cmd: 'unlock_pdf',
    getArgs: (files, ui) => ({ file: files[0], password: ui.password || '' }),
  },
  'replace-text': {
    cmd: 'replace_text',
    getArgs: (files, ui) => ({
      file: files[0],
      searchText: ui.searchText || '',
      replaceText: ui.replaceText || '',
    }),
  },
  'qr-generator': {
    cmd: 'generate_qr',
    getArgs: (_files, ui) => ({ text: ui.qrText || 'https://example.com' }),
  },
  fill: {
    cmd: 'fill_pdf_form',
    getArgs: (files, ui) => ({ file: files[0], fields: ui.fields || {} }),
  },
  viewer: {
    cmd: '',
    getArgs: () => ({}),
  },
  // ─── LibreOffice 文档互转 ───
  'word-to-pdf': {
    cmd: 'word_to_pdf',
    getArgs: (files) => ({ file: files[0] }),
  },
  'ppt-to-pdf': {
    cmd: 'ppt_to_pdf',
    getArgs: (files) => ({ file: files[0] }),
  },
  'excel-to-pdf': {
    cmd: 'excel_to_pdf',
    getArgs: (files) => ({ file: files[0] }),
  },
  'epub-to-pdf': {
    cmd: 'epub_to_pdf',
    getArgs: (files) => ({ file: files[0] }),
  },
  'txt-to-pdf': {
    cmd: 'word_to_pdf',
    getArgs: (files) => ({ file: files[0] }),
  },
  'rtf-to-pdf': {
    cmd: 'word_to_pdf',
    getArgs: (files) => ({ file: files[0] }),
  },
  'pdf-to-word': {
    cmd: 'pdf_to_word',
    getArgs: (files) => ({ file: files[0] }),
  },
  'pdf-to-ppt': {
    cmd: 'pdf_to_ppt',
    getArgs: (files) => ({ file: files[0] }),
  },
  'pdf-to-excel': {
    cmd: 'pdf_to_excel',
    getArgs: (files) => ({ file: files[0] }),
  },
  'pdf-to-html': {
    cmd: 'pdf_to_html',
    getArgs: (files) => ({ file: files[0] }),
  },
  'pdf-to-epub': {
    cmd: 'pdf_to_epub',
    getArgs: (files) => ({ file: files[0] }),
  },
  'pdf-to-pdfa': {
    cmd: 'pdf_to_pdfa',
    getArgs: (files) => ({ file: files[0] }),
  },
  // ─── Overlay / Optimize / Bookmarks ───
  overlay: {
    cmd: 'overlay_pdf',
    multiple: true,
    getArgs: (files) => ({ base: files[0], overlay: files[1] }),
  },
  optimize: {
    cmd: 'optimize_pdf',
    getArgs: (files) => ({ file: files[0] }),
  },
  bookmark: {
    cmd: 'add_bookmarks',
    getArgs: (files, ui) => ({ file: files[0], bookmarks: ui.bookmarks || [] }),
  },
  'split-half': {
    cmd: 'split_pages_half',
    getArgs: (files) => ({ file: files[0] }),
  },
  redact: {
    cmd: 'redact_pdf',
    getArgs: (files, ui) => ({ file: files[0], regions: ui.regions || [] }),
  },
  'n-up': {
    cmd: 'n_up_pdf',
    getArgs: (files, ui) => ({ file: files[0], pagesPerSheet: ui.pagesPerSheet || 4 }),
  },
  annotate: {
    cmd: 'add_annotations',
    getArgs: (files, ui) => ({ file: files[0], annotations: ui.annotations || [] }),
  },
  'pwd-generator': {
    cmd: 'generate_password',
    getArgs: (_files, ui) => ({ length: ui.pwdLength || 16 }),
  },
  'web-to-pdf': {
    cmd: 'web_to_pdf',
    getArgs: (_files, ui) => ({ url: ui.webUrl || 'https://example.com' }),
  },
  sign: {
    cmd: 'sign_pdf',
    getArgs: (files, ui) => ({
      file: files[0],
      signatureImage: ui.signatureImage || '',
      page: ui.signPage || 1,
      x: ui.signX || 100,
      y: ui.signY || 100,
      width: ui.signWidth || 200,
      height: ui.signHeight || 80,
    }),
  },
  repair: {
    cmd: 'repair_pdf',
    getArgs: (files) => ({ file: files[0] }),
  },
  compare: {
    cmd: 'compare_pdfs',
    multiple: true,
    getArgs: (files) => ({ base: files[0], compare: files[1] }),
  },
  'markdown-to-pdf': {
    cmd: 'markdown_to_pdf',
    getArgs: (files) => ({ file: files[0] }),
  },
};

// File filter presets
const FILE_FILTERS: Record<string, { name: string; extensions: string[] }[]> = {
  pdf: [{ name: 'PDF 文件', extensions: ['pdf'] }],
  image: [
    { name: '图片文件', extensions: ['jpg', 'jpeg', 'png', 'webp', 'bmp', 'tiff', 'heic'] },
  ],
  mixed: [
    { name: '支持的文件', extensions: ['pdf', 'jpg', 'jpeg', 'png', 'webp'] },
  ],
  word: [
    { name: 'Word 文档', extensions: ['doc', 'docx', 'odt'] },
    { name: '文本文件', extensions: ['txt', 'rtf'] },
  ],
  ppt: [
    { name: 'PowerPoint 演示文稿', extensions: ['ppt', 'pptx', 'odp'] },
  ],
  excel: [
    { name: 'Excel 电子表格', extensions: ['xls', 'xlsx', 'ods'] },
  ],
  ebook: [
    { name: '电子书文件', extensions: ['epub'] },
  ],
  document: [
    { name: '文档文件', extensions: ['doc', 'docx', 'odt', 'ppt', 'pptx', 'xls', 'xlsx', 'txt', 'rtf', 'epub'] },
  ],
  markdown: [
    { name: 'Markdown 文件', extensions: ['md', 'markdown'] },
  ],
};

function fileNameFromPath(path: string): string {
  const parts = path.replace(/\\/g, '/').split('/');
  return parts[parts.length - 1] || path;
}

export const ToolDetailView: React.FC<ToolDetailViewProps> = ({ tool, onBack, iconMap }) => {
  const [filePaths, setFilePaths] = useState<string[]>([]);
  const [isProcessing, setIsProcessing] = useState(false);
  const [isCompleted, setIsCompleted] = useState(false);
  const [resultPath, setResultPath] = useState<string>('');
  const [error, setError] = useState<string>('');
  // UI settings state
  const [settings, setSettings] = useState<Record<string, unknown>>({
    splitMode: 'pages',
    pagesPerGroup: 2,
  });
  // Split tool state: result files + currently selected file index
  const [splitResult, setSplitResult] = useState<{
    files: { path: string; name: string; pages: number }[];
    output_dir: string;
  } | null>(null);
  const [selectedSplitFileIdx, setSelectedSplitFileIdx] = useState(0);

  // Rotate tool state: current page, total pages, per-page CSS rotations, doc rotation angle
  const [rotatePage, setRotatePage] = useState(1);
  const [rotateTotalPages, setRotateTotalPages] = useState(0);
  const [rotatePageRots, setRotatePageRots] = useState<Record<number, number>>({});
  const [docRotationAngle, setDocRotationAngle] = useState(90);
  // Password generator result
  const [pwdResult, setPwdResult] = useState<string>('');
  // PDF to images: count of generated images
  const [imageCount, setImageCount] = useState(0);

  // When a file is selected for rotate, fetch total page count
  useEffect(() => {
    if (tool.id === 'rotate' && filePaths[0]) {
      invoke<Record<string, unknown>>('get_pdf_info', { file: filePaths[0] })
        .then((info) => {
          const total = (info.pages as number) || 1;
          setRotateTotalPages(total);
          setRotatePage(1);
          setRotatePageRots({});
        })
        .catch(() => {});
    }
  }, [tool.id, filePaths[0]]);

  const Icon = iconMap[tool.icon] || FileText;
  const isViewer = tool.id === 'viewer';
  const isPwdGen = tool.id === 'pwd-generator';
  const isQrGen = tool.id === 'qr-generator';
  const isWebToPdf = tool.id === 'web-to-pdf';
  const isSign = tool.id === 'sign';
  const cmdConfig = isViewer ? null : CMD_MAP[tool.id];

  const handleSelectFiles = async () => {
    const filterType =
      tool.id === 'img-to-pdf' || tool.id?.startsWith('heic') || tool.id?.startsWith('webp')
        ? 'image'
        : tool.id === 'merge' || tool.id === 'overlay' || tool.id === 'compare'
          ? 'mixed'
          : tool.id === 'word-to-pdf' || tool.id === 'txt-to-pdf' || tool.id === 'rtf-to-pdf'
            ? 'word'
            : tool.id === 'ppt-to-pdf'
              ? 'ppt'
              : tool.id === 'excel-to-pdf'
                ? 'excel'
                : tool.id === 'epub-to-pdf'
                  ? 'ebook'
                  : tool.id === 'markdown-to-pdf'
                    ? 'markdown'
                    : tool.id === 'pdf-to-word' || tool.id === 'pdf-to-ppt' || tool.id === 'pdf-to-excel'
                      || tool.id === 'pdf-to-html' || tool.id === 'pdf-to-pdfa' || tool.id === 'pdf-to-epub'
                      ? 'pdf'
                      : 'pdf';

    const selected = await dialogOpen({
      multiple: cmdConfig?.multiple ?? false,
      filters: FILE_FILTERS[filterType],
      title: `选择文件 - ${tool.name}`,
    });

    if (selected) {
      const paths = Array.isArray(selected) ? selected : [selected];
      setFilePaths((prev) => [...prev, ...paths]);
      setError('');
    }
  };

  const removeFile = (index: number) => {
    setFilePaths((prev) => prev.filter((_, i) => i !== index));
  };

  const handleProcess = async () => {
    setIsProcessing(true);
    setError('');

    try {
      let result: unknown;

      if (tool.id === 'split') {
        // split 工具在 handleProcess 中直接处理，绕过 CMD_MAP
        const splitMode = (settings.splitMode as string) || 'pages';
        if (splitMode === 'pages') {
          const pagesPerGroup = (settings.pagesPerGroup as number) || 2;
          result = await invoke('split_pdf_pages', {
            file: filePaths[0],
            pagesPerGroup: pagesPerGroup,
          });
        } else {
          const ranges = (settings.ranges as string) || null;
          result = await invoke('split_pdf_ranges', {
            file: filePaths[0],
            ranges: ranges,
          });
        }
        const sr = result as { files: { path: string; name: string; pages: number }[]; output_dir: string };
        setSplitResult(sr);
        setResultPath(sr.files[0]?.path || '');
        setSelectedSplitFileIdx(0);
      } else if (tool.id === 'rotate') {
        result = await invoke('rotate_pages', {
          file: filePaths[0],
          pages: 'all',
          angle: docRotationAngle,
        });
        setResultPath(result as string);
      } else if (tool.id === 'pdf-to-img') {
        // 使用前端 pdf.js 渲染 PDF 页面为图片，无需系统级依赖
        const format = (settings.format as string) || 'png';
        const workerUrl = new URL('pdfjs-dist/build/pdf.worker.min.mjs', import.meta.url).toString();
        GlobalWorkerOptions.workerSrc = workerUrl;

        const b64 = await invoke<string>('read_pdf_bytes', { path: filePaths[0] });
        const binary = atob(b64);
        const len = binary.length;
        const bytes = new Uint8Array(len);
        for (let i = 0; i < len; i++) {
          bytes[i] = binary.charCodeAt(i);
        }

        const pdf = await getDocument({ data: bytes }).promise;
        const outputPaths: string[] = [];
        const scale = 2; // 2x 缩放，高清输出

        for (let pageNum = 1; pageNum <= pdf.numPages; pageNum++) {
          const page = await pdf.getPage(pageNum);
          const viewport = page.getViewport({ scale });
          const canvas = document.createElement('canvas');
          canvas.width = viewport.width;
          canvas.height = viewport.height;
          await page.render({ canvas, viewport }).promise;

          const mimeType = format === 'jpg' ? 'image/jpeg' : 'image/png';
          const dataUrl = canvas.toDataURL(mimeType, format === 'jpg' ? 0.92 : undefined);
          const base64 = dataUrl.split(',')[1]; // 去掉 data:image/...;base64, 前缀

          const path = await invoke<string>('save_image_base64', { base64Data: base64, format });
          outputPaths.push(path);
          page.cleanup();
        }

        pdf.destroy();
        result = outputPaths;
        setImageCount(outputPaths.length);
        if (outputPaths.length > 0) {
          setResultPath(outputPaths[0]);
        }
      } else if (isPwdGen) {
        result = await invoke('generate_password', { length: settings.pwdLength || 16 });
        setPwdResult(result as string);
      } else {
        if (!cmdConfig) {
          setError('该工具尚未集成后端处理命令');
          setIsProcessing(false);
          return;
        }
        const args = cmdConfig.getArgs(filePaths, settings);
        result = await invoke(cmdConfig.cmd, args);
        if (Array.isArray(result)) {
          setResultPath((result as string[])[0] || '');
        } else {
          setResultPath(result as string);
        }
      }

      setIsProcessing(false);
      setIsCompleted(true);
    } catch (err: any) {
      setIsProcessing(false);
      setError(typeof err === 'string' ? err : err?.message || err?.toString() || '处理失败');
    }
  };

  const handleOpenFile = async () => {
    if (!resultPath) return;
    try {
      await invoke('open_file_location', { path: resultPath });
    } catch (e) {
      setError('无法打开文件: ' + e);
    }
  };

  const handleOpenFolder = async () => {
    const target = splitResult?.output_dir || resultPath;
    if (!target) return;
    try {
      if (splitResult) {
        // 分割模式下直接打开目录内容
        await invoke('open_file_location', { path: target });
      } else {
        // 其他模式打开文件所在文件夹并选中文件
        await invoke('open_folder_and_select', { path: target });
      }
    } catch (e) {
      setError('无法打开文件夹: ' + e);
    }
  };

  const selectSplitFile = (idx: number) => {
    if (!splitResult) return;
    setSelectedSplitFileIdx(idx);
    setResultPath(splitResult.files[idx]?.path || '');
  };

  const handleReset = () => {
    setIsCompleted(false);
    setFilePaths([]);
    setResultPath('');
    setError('');
    setSplitResult(null);
    setSelectedSplitFileIdx(0);
    setPwdResult('');
    setImageCount(0);
  };

  const handleSaveAs = async () => {
    if (!resultPath) return;
    const ext = resultPath.split('.').pop() || 'pdf';
    const savePath = await dialogSave({
      defaultPath: `output.${ext}`,
      filters: [{ name: '文件', extensions: [ext] }],
    });
    if (savePath) {
      await invoke('save_file_to', { source: resultPath, dest: savePath });
    }
  };

  const updateSetting = (key: string, value: unknown) => {
    setSettings((prev) => ({ ...prev, [key]: value }));
  };

  // ─── Tool-specific settings UI ───

  const renderSpecificSettings = () => {
    switch (tool.id) {
      case 'merge':
        return (
          <SettingsPanel icon={Layers} color="blue" title="合并设置">
            <div className="flex items-center justify-between">
              <span className="text-xs text-zinc-500">合并模式</span>
              <select
                className="text-xs bg-zinc-50 border-none rounded-lg py-1 px-2 focus:ring-1 focus:ring-blue-500"
                onChange={(e) => updateSetting('mode', e.target.value)}
              >
                <option>顺序合并</option>
                <option>交替合并</option>
              </select>
            </div>
            <p className="text-[10px] text-zinc-400 italic mt-2">文件顺序决定合并顺序</p>
          </SettingsPanel>
        );
      case 'split': {
        const splitMode = (settings.splitMode as string) || 'pages';
        const pagesPerGroup = (settings.pagesPerGroup as number) || 2;
        return (
          <SettingsPanel icon={Scissors} color="indigo" title="拆分设置">
            <div className="space-y-4">
              {/* 拆分模式下拉框 */}
              <div className="flex items-center justify-between">
                <span className="text-xs text-zinc-500">拆分模式</span>
                <select
                  value={splitMode}
                  className="text-xs bg-zinc-50 border-none rounded-lg py-1.5 px-3 focus:ring-2 focus:ring-indigo-500"
                  onChange={(e) => updateSetting('splitMode', e.target.value)}
                >
                  <option value="pages">按页分割</option>
                  <option value="ranges">指定页码分割</option>
                </select>
              </div>

              {/* 按页分割：每 N 页一组 */}
              {splitMode === 'pages' && (
                <div className="flex items-center gap-3">
                  <span className="text-xs text-zinc-500">每</span>
                  <input
                    type="number"
                    min={1}
                    value={pagesPerGroup}
                    className="w-16 text-xs text-center bg-zinc-50 border-none rounded-lg py-1.5 px-2 focus:ring-2 focus:ring-indigo-500"
                    onChange={(e) => updateSetting('pagesPerGroup', parseInt(e.target.value) || 2)}
                  />
                  <span className="text-xs text-zinc-500">页合并为一个 PDF</span>
                </div>
              )}

              {/* 指定页码分割：页码范围输入 */}
              {splitMode === 'ranges' && (
                <div className="space-y-1">
                  <span className="text-xs text-zinc-500">页码范围</span>
                  <input
                    type="text"
                    placeholder="例如: 1-5, 8, 11-13"
                    className="w-full text-xs bg-zinc-50 border-none rounded-lg py-2 px-3 focus:ring-2 focus:ring-indigo-500"
                    onChange={(e) => updateSetting('ranges', e.target.value)}
                  />
                </div>
              )}
            </div>
          </SettingsPanel>
        );
      }
      case 'compress':
        return (
          <SettingsPanel icon={Shrink} color="emerald" title="压缩级别">
            <div className="space-y-6">
              <div className="flex justify-between text-[10px] font-bold text-zinc-400 px-1">
                <span>高清</span>
                <span className="text-emerald-500">平衡 (推荐)</span>
                <span>极致压缩</span>
              </div>
              <input
                type="range"
                min="1"
                max="3"
                defaultValue="2"
                className="w-full h-1.5 bg-zinc-100 rounded-lg appearance-none cursor-pointer accent-emerald-500"
                onChange={(e) => updateSetting('level', parseInt(e.target.value))}
              />
            </div>
          </SettingsPanel>
        );
      case 'watermark':
        return (
          <SettingsPanel icon={ShieldHalf} color="rose" title="水印设置">
            <input
              type="text"
              placeholder="输入水印文本..."
              className="w-full text-sm bg-zinc-50 border-zinc-100 rounded-xl py-2 px-3 mb-4 focus:ring-2 focus:ring-rose-500"
              onChange={(e) => updateSetting('watermarkText', e.target.value)}
            />
            <div className="grid grid-cols-2 gap-2">
              <div className="space-y-1">
                <span className="text-[10px] text-zinc-400">透明度</span>
                <input
                  type="range"
                  min="0"
                  max="100"
                  defaultValue="30"
                  className="w-full h-1 bg-zinc-100 rounded-lg appearance-none accent-rose-500"
                  onChange={(e) => updateSetting('opacity', parseInt(e.target.value) / 100)}
                />
              </div>
              <div className="space-y-1">
                <span className="text-[10px] text-zinc-400">旋转角度</span>
                <input
                  type="number"
                  defaultValue="45"
                  className="w-full text-[10px] bg-zinc-50 border-none rounded py-1 px-2"
                  onChange={(e) => updateSetting('angle', parseInt(e.target.value))}
                />
              </div>
            </div>
          </SettingsPanel>
        );
      case 'protect':
        return (
          <SettingsPanel icon={Lock} color="red" title="加密设置">
            <div className="space-y-4">
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">访问密码</span>
                <input
                  type="password"
                  placeholder="设置打开文档的密码"
                  className="w-full text-xs bg-zinc-50 border-none rounded-lg py-2 px-3 focus:ring-2 focus:ring-red-500"
                  onChange={(e) => updateSetting('password', e.target.value)}
                />
              </div>
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">确认密码</span>
                <input
                  type="password"
                  placeholder="再次输入密码"
                  className="w-full text-xs bg-zinc-50 border-none rounded-lg py-2 px-3 focus:ring-2 focus:ring-red-500"
                />
              </div>
            </div>
          </SettingsPanel>
        );
      case 'crop':
        return (
          <SettingsPanel icon={Crop} color="teal" title="裁剪设置">
            <div className="grid grid-cols-2 gap-3">
              <div className="space-y-1">
                <span className="text-[10px] text-zinc-400">X 偏移</span>
                <input type="number" defaultValue={0} className="w-full text-xs bg-zinc-50 border-none rounded-lg py-2 px-3 focus:ring-2 focus:ring-teal-500" onChange={e => updateSetting('x', parseFloat(e.target.value) || 0)} />
              </div>
              <div className="space-y-1">
                <span className="text-[10px] text-zinc-400">Y 偏移</span>
                <input type="number" defaultValue={0} className="w-full text-xs bg-zinc-50 border-none rounded-lg py-2 px-3 focus:ring-2 focus:ring-teal-500" onChange={e => updateSetting('y', parseFloat(e.target.value) || 0)} />
              </div>
              <div className="space-y-1">
                <span className="text-[10px] text-zinc-400">宽度</span>
                <input type="number" defaultValue={595} className="w-full text-xs bg-zinc-50 border-none rounded-lg py-2 px-3 focus:ring-2 focus:ring-teal-500" onChange={e => updateSetting('width', parseFloat(e.target.value) || 0)} />
              </div>
              <div className="space-y-1">
                <span className="text-[10px] text-zinc-400">高度</span>
                <input type="number" defaultValue={842} className="w-full text-xs bg-zinc-50 border-none rounded-lg py-2 px-3 focus:ring-2 focus:ring-teal-500" onChange={e => updateSetting('height', parseFloat(e.target.value) || 0)} />
              </div>
            </div>
          </SettingsPanel>
        );
      case 'resize':
        return (
          <SettingsPanel icon={StretchHorizontal} color="teal" title="调整页面大小">
            <div className="grid grid-cols-2 gap-3">
              <div className="space-y-1">
                <span className="text-[10px] text-zinc-400">新宽度 (pt)</span>
                <input type="number" defaultValue={595} className="w-full text-xs bg-zinc-50 border-none rounded-lg py-2 px-3 focus:ring-2 focus:ring-teal-500" onChange={e => updateSetting('width', parseFloat(e.target.value) || 0)} />
              </div>
              <div className="space-y-1">
                <span className="text-[10px] text-zinc-400">新高度 (pt)</span>
                <input type="number" defaultValue={842} className="w-full text-xs bg-zinc-50 border-none rounded-lg py-2 px-3 focus:ring-2 focus:ring-teal-500" onChange={e => updateSetting('height', parseFloat(e.target.value) || 0)} />
              </div>
            </div>
          </SettingsPanel>
        );
      case 'fill':
        return <FillFormSettings updateSetting={updateSetting} />;

      case 'delete':
        return (
          <SettingsPanel icon={Trash2} color="red" title="删除页面设置">
            <div className="space-y-2">
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">要删除的页码范围</span>
                <input
                  type="text"
                  defaultValue="1"
                  placeholder="例如: 2,5-8,10"
                  className="w-full text-xs bg-zinc-50 border border-zinc-100 rounded-lg py-2 px-3 focus:ring-2 focus:ring-red-500"
                  onChange={(e) => updateSetting('pages', e.target.value)}
                />
                <p className="text-[10px] text-zinc-400 italic">
                  支持单个页码和范围，用逗号分隔，如: 1,3-5,8
                </p>
              </div>
            </div>
          </SettingsPanel>
        );

      case 'extract-pages':
        return (
          <SettingsPanel icon={FileUp} color="blue" title="提取页面设置">
            <div className="space-y-2">
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">要提取的页码范围</span>
                <input
                  type="text"
                  defaultValue="1"
                  placeholder="例如: 1,3-5,8"
                  className="w-full text-xs bg-zinc-50 border border-zinc-100 rounded-lg py-2 px-3 focus:ring-2 focus:ring-blue-500"
                  onChange={(e) => updateSetting('pages', e.target.value)}
                />
                <p className="text-[10px] text-zinc-400 italic">
                  提取指定页面为新文件，支持: 1,3-5,8
                </p>
              </div>
            </div>
          </SettingsPanel>
        );

      case 'reorder':
        return (
          <SettingsPanel icon={LayoutGrid} color="indigo" title="页面重排设置">
            <div className="space-y-2">
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">新的页面顺序</span>
                <input
                  type="text"
                  defaultValue="1"
                  placeholder="例如: 3,1,4,2"
                  className="w-full text-xs bg-zinc-50 border border-zinc-100 rounded-lg py-2 px-3 focus:ring-2 focus:ring-indigo-500"
                  onChange={(e) => {
                    const nums = e.target.value
                      .split(',')
                      .map((s) => parseInt(s.trim()))
                      .filter((n) => !isNaN(n));
                    updateSetting('newOrder', nums.length > 0 ? nums : [1]);
                  }}
                />
                <p className="text-[10px] text-zinc-400 italic">
                  输入新顺序的页码，用逗号隔开，如: 3,1,4,2
                </p>
              </div>
            </div>
          </SettingsPanel>
        );

      case 'page-num':
        return (
          <SettingsPanel icon={ListOrdered} color="orange" title="页码设置">
            <div className="space-y-4">
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">位置</span>
                <select
                  className="w-full text-xs bg-zinc-50 border border-zinc-100 rounded-lg py-2 px-3 focus:ring-2 focus:ring-orange-500"
                  onChange={(e) => updateSetting('position', e.target.value)}
                >
                  <option value="bottom-center">底部居中</option>
                  <option value="bottom-left">底部靠左</option>
                  <option value="bottom-right">底部靠右</option>
                  <option value="top-center">顶部居中</option>
                  <option value="top-left">顶部靠左</option>
                  <option value="top-right">顶部靠右</option>
                </select>
              </div>
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">起始页码</span>
                <input
                  type="number"
                  min={1}
                  defaultValue={1}
                  className="w-full text-xs bg-zinc-50 border border-zinc-100 rounded-lg py-2 px-3 focus:ring-2 focus:ring-orange-500"
                  onChange={(e) => updateSetting('startNum', parseInt(e.target.value) || 1)}
                />
              </div>
            </div>
          </SettingsPanel>
        );

      case 'unlock':
        return (
          <SettingsPanel icon={Unlock as React.ElementType} color="green" title="解密设置">
            <div className="space-y-2">
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">文档密码</span>
                <input
                  type="password"
                  placeholder="输入 PDF 文档密码"
                  className="w-full text-xs bg-zinc-50 border border-zinc-100 rounded-lg py-2 px-3 focus:ring-2 focus:ring-green-500"
                  onChange={(e) => updateSetting('password', e.target.value)}
                />
                <p className="text-[10px] text-zinc-400 italic">
                  输入加密 PDF 的访问密码以解除保护
                </p>
              </div>
            </div>
          </SettingsPanel>
        );

      case 'pdf-to-img':
        return (
          <SettingsPanel icon={FileImage} color="amber" title="输出格式">
            <div className="space-y-2">
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">图片格式</span>
                <select
                  className="w-full text-xs bg-zinc-50 border border-zinc-100 rounded-lg py-2 px-3 focus:ring-2 focus:ring-amber-500"
                  onChange={(e) => updateSetting('format', e.target.value)}
                >
                  <option value="png">PNG（高清）</option>
                  <option value="jpg">JPG（较小体积）</option>
                </select>
                <p className="text-[10px] text-zinc-400 italic">
                  通过浏览器引擎渲染 PDF 页面，无需系统依赖
                </p>
              </div>
            </div>
          </SettingsPanel>
        );

      case 'meta-edit':
        return (
          <SettingsPanel icon={Info} color="slate" title="元数据设置">
            <div className="space-y-3">
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">标题</span>
                <input
                  type="text"
                  placeholder="文档标题"
                  className="w-full text-xs bg-zinc-50 border border-zinc-100 rounded-lg py-2 px-3 focus:ring-2 focus:ring-zinc-500"
                  onChange={(e) => {
                    const prev = settings.metadata as Record<string, string> || {};
                    updateSetting('metadata', { ...prev, Title: e.target.value });
                  }}
                />
              </div>
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">作者</span>
                <input
                  type="text"
                  placeholder="文档作者"
                  className="w-full text-xs bg-zinc-50 border border-zinc-100 rounded-lg py-2 px-3 focus:ring-2 focus:ring-zinc-500"
                  onChange={(e) => {
                    const prev = settings.metadata as Record<string, string> || {};
                    updateSetting('metadata', { ...prev, Author: e.target.value });
                  }}
                />
              </div>
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">主题</span>
                <input
                  type="text"
                  placeholder="文档主题"
                  className="w-full text-xs bg-zinc-50 border border-zinc-100 rounded-lg py-2 px-3 focus:ring-2 focus:ring-zinc-500"
                  onChange={(e) => {
                    const prev = settings.metadata as Record<string, string> || {};
                    updateSetting('metadata', { ...prev, Subject: e.target.value });
                  }}
                />
              </div>
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">关键词</span>
                <input
                  type="text"
                  placeholder="关键词，用逗号分隔"
                  className="w-full text-xs bg-zinc-50 border border-zinc-100 rounded-lg py-2 px-3 focus:ring-2 focus:ring-zinc-500"
                  onChange={(e) => {
                    const prev = settings.metadata as Record<string, string> || {};
                    updateSetting('metadata', { ...prev, Keywords: e.target.value });
                  }}
                />
              </div>
            </div>
          </SettingsPanel>
        );

      case 'qr-generator':
        return (
          <SettingsPanel icon={QrCode} color="purple" title="二维码内容">
            <div className="space-y-2">
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">文本或链接</span>
                <input
                  type="text"
                  defaultValue="https://example.com"
                  placeholder="输入二维码包含的文字或链接"
                  className="w-full text-xs bg-zinc-50 border border-zinc-100 rounded-lg py-2 px-3 focus:ring-2 focus:ring-purple-500"
                  onChange={(e) => updateSetting('qrText', e.target.value)}
                />
                <p className="text-[10px] text-zinc-400 italic">
                  输入文本或链接，生成对应的二维码图片
                </p>
              </div>
            </div>
          </SettingsPanel>
        );

      case 'bookmark':
        return <BookmarkSettings updateSetting={updateSetting} />;

      case 'replace-text':
        return (
          <SettingsPanel icon={Replace} color="blue" title="文字替换设置">
            <div className="space-y-3">
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">查找内容</span>
                <input
                  type="text"
                  placeholder="输入要查找的文字..."
                  className="w-full text-sm bg-zinc-50 border border-zinc-100 rounded-xl py-2 px-3 focus:ring-2 focus:ring-blue-500"
                  onChange={(e) => updateSetting('searchText', e.target.value)}
                />
              </div>
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">替换为</span>
                <input
                  type="text"
                  placeholder="输入替换后的文字..."
                  className="w-full text-sm bg-zinc-50 border border-zinc-100 rounded-xl py-2 px-3 focus:ring-2 focus:ring-blue-500"
                  onChange={(e) => updateSetting('replaceText', e.target.value)}
                />
              </div>
            </div>
            <p className="text-[10px] text-zinc-400 italic mt-3">
              替换后文字保持原有字体、字号和样式不变
            </p>
          </SettingsPanel>
        );

      case 'split-half':
        return (
          <SettingsPanel icon={BookOpenCheck as React.ElementType} color="indigo" title="页面裁半说明">
            <p className="text-xs text-zinc-500 leading-relaxed">
              将 PDF 的每一页从中间垂直裁切为左右两半，每半页成为新 PDF 中的独立页面。适用于将书本扫描件、双栏文档等恢复为正常单页布局。
            </p>
            <div className="mt-3 p-3 bg-indigo-50 rounded-xl">
              <p className="text-[10px] text-indigo-700 font-medium">
                例：1 页双栏扫描 → 2 页单栏 PDF
              </p>
            </div>
          </SettingsPanel>
        );

      case 'n-up':
        return (
          <SettingsPanel icon={Grid3X3 as React.ElementType} color="indigo" title="N-up 排版设置">
            <div className="space-y-3">
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">每页排列页数</span>
                <select
                  defaultValue={4}
                  className="w-full text-xs bg-zinc-50 border border-zinc-100 rounded-lg py-2 px-3 focus:ring-2 focus:ring-indigo-500"
                  onChange={(e) => updateSetting('pagesPerSheet', parseInt(e.target.value))}
                >
                  <option value={2}>2 页 (2×1)</option>
                  <option value={4}>4 页 (2×2)</option>
                  <option value={6}>6 页 (3×2)</option>
                  <option value={8}>8 页 (4×2)</option>
                  <option value={9}>9 页 (3×3)</option>
                  <option value={16}>16 页 (4×4)</option>
                </select>
              </div>
            </div>
            <p className="text-[10px] text-zinc-400 italic mt-2">
              将多页 PDF 内容缩小排列到一张纸上。所有页面使用统一的尺寸。
            </p>
          </SettingsPanel>
        );

      case 'annotate':
        return <AnnotateSettings updateSetting={updateSetting} />;

      case 'pwd-generator':
        return (
          <SettingsPanel icon={Key as React.ElementType} color="purple" title="密码设置">
            <div className="space-y-3">
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">密码长度</span>
                <input
                  type="number"
                  min={4}
                  max={128}
                  defaultValue={16}
                  className="w-full text-xs bg-zinc-50 border border-zinc-100 rounded-lg py-2 px-3 focus:ring-2 focus:ring-purple-500"
                  onChange={(e) => updateSetting('pwdLength', parseInt(e.target.value) || 16)}
                />
              </div>
            </div>
            <p className="text-[10px] text-zinc-400 italic mt-2">
              点击处理生成随机高强度密码，不含易混淆字符（0O1lI等）
            </p>
          </SettingsPanel>
        );

      case 'redact':
        return <RedactSettings updateSetting={updateSetting} />;

      case 'compare':
        return (
          <SettingsPanel icon={SplitSquareHorizontal as React.ElementType} color="amber" title="比较设置">
            <p className="text-xs text-zinc-500 leading-relaxed">
              智能对比两份 PDF 文件的内容差异。选择两个 PDF 文件，差异页面将使用黄色高亮标记。
            </p>
            <div className="mt-3 p-3 bg-amber-50 rounded-xl space-y-1">
              <p className="text-[10px] text-amber-700 font-medium">
                需要选择两个 PDF 文件
              </p>
              <p className="text-[10px] text-amber-500">
                第一个为基础文件，第二个为比较文件
              </p>
            </div>
          </SettingsPanel>
        );

      case 'repair':
        return (
          <SettingsPanel icon={HeartPulse as React.ElementType} color="red" title="修复说明">
            <p className="text-xs text-zinc-500 leading-relaxed">
              尝试修复损坏的 PDF 文件。先尝试正常加载并重新保存以修复结构性问题；如果失败，会自动扫描文件内容重建交叉引用表。
            </p>
            <div className="mt-3 p-3 bg-red-50 rounded-xl space-y-1">
              <p className="text-[10px] text-red-700 font-medium">
                适用于：打开报错、页面丢失、结构损坏的 PDF
              </p>
              <p className="text-[10px] text-red-500">
                严重损坏的文件可能无法完全恢复
              </p>
            </div>
          </SettingsPanel>
        );

      case 'markdown-to-pdf':
        return (
          <SettingsPanel icon={Terminal as React.ElementType} color="green" title="Markdown 转换设置">
            <p className="text-xs text-zinc-500 leading-relaxed">
              将 Markdown 文件渲染并导出为 PDF 文档。支持标题、列表、代码块、引用块和水平线等元素。
            </p>
            <div className="mt-3 grid grid-cols-2 gap-2">
              <div className="p-2 bg-green-50 rounded-lg">
                <p className="text-[10px] font-bold text-green-700">支持</p>
                <p className="text-[9px] text-green-600"># H1 / ## H2 / ### H3</p>
                <p className="text-[9px] text-green-600">- 无序 / 1. 有序列表</p>
                <p className="text-[9px] text-green-600">``` 代码块</p>
                <p className="text-[9px] text-green-600">&gt; 引用 / --- 分隔线</p>
              </div>
              <div className="p-2 bg-zinc-50 rounded-lg">
                <p className="text-[10px] font-bold text-zinc-700">输出</p>
                <p className="text-[9px] text-zinc-600">A4 页面尺寸</p>
                <p className="text-[9px] text-zinc-600">自动分页</p>
                <p className="text-[9px] text-zinc-600">Helvetica 字体</p>
                <p className="text-[9px] text-zinc-600">代码用 Courier</p>
              </div>
            </div>
          </SettingsPanel>
        );

      case 'web-to-pdf':
        return (
          <SettingsPanel icon={Globe} color="blue" title="网页转 PDF">
            <div className="space-y-3">
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">网页地址 URL</span>
                <input
                  type="url"
                  defaultValue="https://example.com"
                  placeholder="输入网页 URL..."
                  className="w-full text-sm bg-zinc-50 border border-zinc-100 rounded-xl py-2 px-3 focus:ring-2 focus:ring-blue-500"
                  onChange={(e) => updateSetting('webUrl', e.target.value)}
                />
              </div>
              <div className="p-3 bg-amber-50 rounded-xl">
                <p className="text-[10px] text-amber-700 font-medium flex items-center gap-1">
                  <Globe className="w-3 h-3 flex-shrink-0" />
                  需要联网获取网页内容
                </p>
                <p className="text-[10px] text-amber-600 mt-1">
                  转换质量取决于网页结构和系统上的 LibreOffice 引擎。
                </p>
              </div>
            </div>
          </SettingsPanel>
        );

      case 'sign':
        return (
          <SettingsPanel icon={Signature} color="rose" title="签署设置">
            <div className="space-y-4">
              {/* 签名图片选择 */}
              <div className="space-y-1">
                <span className="text-xs text-zinc-500">签名图片 (PNG/JPG)</span>
                <button
                  onClick={async () => {
                    const selected = await dialogOpen({
                      multiple: false,
                      filters: [{ name: '签名图片', extensions: ['png', 'jpg', 'jpeg'] }],
                      title: '选择签名图片',
                    });
                    if (selected) {
                      const path = Array.isArray(selected) ? selected[0] : selected;
                      updateSetting('signatureImage', path);
                    }
                  }}
                  className="w-full py-3 bg-zinc-50 border-2 border-dashed border-zinc-200 rounded-xl text-xs text-zinc-500 hover:border-rose-300 hover:bg-rose-50 transition-all"
                >
                  {settings.signatureImage ? (
                    <span className="text-rose-600 font-medium truncate block px-2">
                      {fileNameFromPath(settings.signatureImage as string)}
                    </span>
                  ) : (
                    <span>点击选择签名图片</span>
                  )}
                </button>
              </div>

              {/* 位置设置 */}
              <div className="grid grid-cols-2 gap-3">
                <div className="space-y-1">
                  <span className="text-[10px] text-zinc-400">页码</span>
                  <input type="number" min={1} defaultValue={1}
                    className="w-full text-xs bg-zinc-50 border border-zinc-100 rounded-lg py-2 px-3 focus:ring-2 focus:ring-rose-500"
                    onChange={e => updateSetting('signPage', parseInt(e.target.value) || 1)} />
                </div>
                <div className="space-y-1">
                  <span className="text-[10px] text-zinc-400">X 位置</span>
                  <input type="number" defaultValue={100}
                    className="w-full text-xs bg-zinc-50 border border-zinc-100 rounded-lg py-2 px-3 focus:ring-2 focus:ring-rose-500"
                    onChange={e => updateSetting('signX', parseFloat(e.target.value) || 0)} />
                </div>
                <div className="space-y-1">
                  <span className="text-[10px] text-zinc-400">Y 位置</span>
                  <input type="number" defaultValue={100}
                    className="w-full text-xs bg-zinc-50 border border-zinc-100 rounded-lg py-2 px-3 focus:ring-2 focus:ring-rose-500"
                    onChange={e => updateSetting('signY', parseFloat(e.target.value) || 0)} />
                </div>
                <div className="space-y-1">
                  <span className="text-[10px] text-zinc-400">宽度</span>
                  <input type="number" min={1} defaultValue={200}
                    className="w-full text-xs bg-zinc-50 border border-zinc-100 rounded-lg py-2 px-3 focus:ring-2 focus:ring-rose-500"
                    onChange={e => updateSetting('signWidth', parseFloat(e.target.value) || 1)} />
                </div>
                <div className="space-y-1">
                  <span className="text-[10px] text-zinc-400">高度</span>
                  <input type="number" min={1} defaultValue={80}
                    className="w-full text-xs bg-zinc-50 border border-zinc-100 rounded-lg py-2 px-3 focus:ring-2 focus:ring-rose-500"
                    onChange={e => updateSetting('signHeight', parseFloat(e.target.value) || 1)} />
                </div>
              </div>
            </div>
          </SettingsPanel>
        );

      default:
        return null;
    }
  };

  // ─── Dynamic Field List for Fill Form ───

  const FillFormSettings = ({ updateSetting: _up }: { updateSetting: (k: string, v: unknown) => void }) => {
    const [fieldList, setFieldList] = useState<{ name: string; value: string }[]>([
      { name: '', value: '' },
    ]);

    const updateFields = (list: { name: string; value: string }[]) => {
      setFieldList(list);
      const obj: Record<string, string> = {};
      list.forEach((f) => { if (f.name.trim()) obj[f.name.trim()] = f.value; });
      _up('fields', obj);
    };

    const addField = () => {
      updateFields([...fieldList, { name: '', value: '' }]);
    };

    const removeField = (idx: number) => {
      const next = fieldList.filter((_, i) => i !== idx);
      updateFields(next.length ? next : [{ name: '', value: '' }]);
    };

    const setField = (idx: number, key: 'name' | 'value', val: string) => {
      const next = fieldList.map((f, i) => (i === idx ? { ...f, [key]: val } : f));
      updateFields(next);
    };

    return (
      <SettingsPanel icon={Edit3} color="blue" title="填写表单字段">
        <div className="space-y-2">
          {fieldList.map((f, i) => (
            <div key={i} className="flex gap-2 items-start">
              <div className="flex-1 space-y-0.5">
                <input
                  type="text"
                  placeholder="字段名称"
                  value={f.name}
                  className="w-full text-[11px] bg-zinc-50 border border-zinc-100 rounded-lg py-1.5 px-2 focus:ring-2 focus:ring-blue-500"
                  onChange={(e) => setField(i, 'name', e.target.value)}
                />
              </div>
              <div className="flex-1 space-y-0.5">
                <input
                  type="text"
                  placeholder="值"
                  value={f.value}
                  className="w-full text-[11px] bg-zinc-50 border border-zinc-100 rounded-lg py-1.5 px-2 focus:ring-2 focus:ring-blue-500"
                  onChange={(e) => setField(i, 'value', e.target.value)}
                />
              </div>
              <button
                onClick={() => removeField(i)}
                className="p-1.5 text-zinc-400 hover:text-red-500 transition-colors flex-shrink-0 mt-0.5"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>
          ))}
          <button
            onClick={addField}
            className="w-full py-1.5 text-xs text-blue-600 border border-dashed border-blue-200 rounded-lg hover:bg-blue-50 transition-colors"
          >
            + 添加字段
          </button>
        </div>
        <p className="text-[10px] text-zinc-400 italic mt-2">
          输入 PDF 表单中的字段名和要填入的值
        </p>
      </SettingsPanel>
    );
  };

  // ─── Dynamic Field List for Bookmarks ───

  const BookmarkSettings = ({ updateSetting: _up }: { updateSetting: (k: string, v: unknown) => void }) => {
    const [bookmarkList, setBookmarkList] = useState<{ title: string; page: number }[]>([
      { title: '第一章', page: 1 },
    ]);

    const updateBookmarks = (list: { title: string; page: number }[]) => {
      setBookmarkList(list);
      const filtered = list.filter((b) => b.title.trim());
      _up('bookmarks', filtered);
    };

    const addBookmark = () => {
      updateBookmarks([...bookmarkList, { title: '', page: 1 }]);
    };

    const removeBookmark = (idx: number) => {
      const next = bookmarkList.filter((_, i) => i !== idx);
      updateBookmarks(next.length ? next : [{ title: '书签', page: 1 }]);
    };

    const setField = (idx: number, key: 'title' | 'page', val: string | number) => {
      const next = bookmarkList.map((f, i) => (i === idx ? { ...f, [key]: val } : f));
      updateBookmarks(next);
    };

    return (
      <SettingsPanel icon={Bookmark as React.ElementType} color="orange" title="书签设置">
        <div className="space-y-2">
          {bookmarkList.map((b, i) => (
            <div key={i} className="flex gap-2 items-center">
              <div className="flex-1">
                <input
                  type="text"
                  placeholder="书签名称"
                  value={b.title}
                  className="w-full text-[11px] bg-zinc-50 border border-zinc-100 rounded-lg py-1.5 px-2 focus:ring-2 focus:ring-orange-500"
                  onChange={(e) => setField(i, 'title', e.target.value)}
                />
              </div>
              <div className="w-16 flex-shrink-0">
                <input
                  type="number"
                  min={1}
                  value={b.page}
                  className="w-full text-[11px] text-center bg-zinc-50 border border-zinc-100 rounded-lg py-1.5 px-1 focus:ring-2 focus:ring-orange-500"
                  onChange={(e) => setField(i, 'page', parseInt(e.target.value) || 1)}
                />
              </div>
              <button
                onClick={() => removeBookmark(i)}
                className="p-1.5 text-zinc-400 hover:text-red-500 transition-colors flex-shrink-0"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>
          ))}
          <button
            onClick={addBookmark}
            className="w-full py-1.5 text-xs text-orange-600 border border-dashed border-orange-200 rounded-lg hover:bg-orange-50 transition-colors"
          >
            + 添加书签
          </button>
        </div>
        <p className="text-[10px] text-zinc-400 italic mt-2">
          设置书签名称和对应的跳转页码
        </p>
      </SettingsPanel>
    );
  };

  // ─── Dynamic Region List for Redact ───

  const RedactSettings = ({ updateSetting: _up }: { updateSetting: (k: string, v: unknown) => void }) => {
    const [regionList, setRegionList] = useState<{ page: number; x: number; y: number; width: number; height: number }[]>([
      { page: 1, x: 100, y: 100, width: 200, height: 30 },
    ]);

    const updateRegions = (list: typeof regionList) => {
      setRegionList(list);
      _up('regions', list.filter((r) => r.width > 0 && r.height > 0));
    };

    const addRegion = () => {
      updateRegions([...regionList, { page: 1, x: 100, y: 100, width: 200, height: 30 }]);
    };

    const removeRegion = (idx: number) => {
      const next = regionList.filter((_, i) => i !== idx);
      updateRegions(next.length ? next : [{ page: 1, x: 100, y: 100, width: 200, height: 30 }]);
    };

    const setField = (idx: number, key: keyof typeof regionList[0], val: string) => {
      const num = parseFloat(val);
      const next = regionList.map((r, i) => (i === idx ? { ...r, [key]: isNaN(num) ? r[key] : num } : r));
      updateRegions(next);
    };

    return (
      <SettingsPanel icon={EyeOff as React.ElementType} color="red" title="密文遮盖区域">
        <div className="space-y-3">
          {regionList.map((r, i) => (
            <div key={i} className="p-3 bg-zinc-50 rounded-xl border border-zinc-100 space-y-2">
              <div className="flex items-center justify-between">
                <span className="text-[10px] font-bold text-zinc-500">区域 {i + 1}</span>
                <button
                  onClick={() => removeRegion(i)}
                  className="p-1 text-zinc-400 hover:text-red-500 transition-colors"
                >
                  <X className="w-3 h-3" />
                </button>
              </div>
              <div className="grid grid-cols-4 gap-2">
                <div className="space-y-0.5">
                  <span className="text-[9px] text-zinc-400">页码</span>
                  <input
                    type="number" min={1}
                    value={r.page}
                    className="w-full text-[10px] bg-white border border-zinc-200 rounded-lg py-1.5 px-2 focus:ring-2 focus:ring-red-500"
                    onChange={(e) => setField(i, 'page', e.target.value)}
                  />
                </div>
                <div className="space-y-0.5">
                  <span className="text-[9px] text-zinc-400">X</span>
                  <input
                    type="number"
                    value={r.x}
                    className="w-full text-[10px] bg-white border border-zinc-200 rounded-lg py-1.5 px-2 focus:ring-2 focus:ring-red-500"
                    onChange={(e) => setField(i, 'x', e.target.value)}
                  />
                </div>
                <div className="space-y-0.5">
                  <span className="text-[9px] text-zinc-400">Y</span>
                  <input
                    type="number"
                    value={r.y}
                    className="w-full text-[10px] bg-white border border-zinc-200 rounded-lg py-1.5 px-2 focus:ring-2 focus:ring-red-500"
                    onChange={(e) => setField(i, 'y', e.target.value)}
                  />
                </div>
                <div className="space-y-0.5">
                  <span className="text-[9px] text-zinc-400">宽度</span>
                  <input
                    type="number" min={1}
                    value={r.width}
                    className="w-full text-[10px] bg-white border border-zinc-200 rounded-lg py-1.5 px-2 focus:ring-2 focus:ring-red-500"
                    onChange={(e) => setField(i, 'width', e.target.value)}
                  />
                </div>
                <div className="space-y-0.5 col-start-2">
                  <span className="text-[9px] text-zinc-400">高度</span>
                  <input
                    type="number" min={1}
                    value={r.height}
                    className="w-full text-[10px] bg-white border border-zinc-200 rounded-lg py-1.5 px-2 focus:ring-2 focus:ring-red-500"
                    onChange={(e) => setField(i, 'height', e.target.value)}
                  />
                </div>
              </div>
            </div>
          ))}
          <button
            onClick={addRegion}
            className="w-full py-1.5 text-xs text-red-600 border border-dashed border-red-200 rounded-lg hover:bg-red-50 transition-colors"
          >
            + 添加遮盖区域
          </button>
        </div>
        <p className="text-[10px] text-zinc-400 italic mt-2">
          设置每个遮盖区域所在的页码和矩形位置（PDF 用户空间单位）
        </p>
      </SettingsPanel>
    );
  };

  // ─── Dynamic Annotation List for Annotate ───

  const AnnotateSettings = ({ updateSetting: _up }: { updateSetting: (k: string, v: unknown) => void }) => {
    const [annotList, setAnnotList] = useState<{ page: number; annotation_type: string; x: number; y: number; width: number; height: number; contents: string }[]>([
      { page: 1, annotation_type: 'Text', x: 100, y: 700, width: 200, height: 50, contents: '注释内容' },
    ]);

    const updateAnnots = (list: typeof annotList) => {
      setAnnotList(list);
      _up('annotations', list.filter((a) => a.width > 0 && a.height > 0));
    };

    const addAnnot = () => {
      updateAnnots([...annotList, { page: 1, annotation_type: 'Text', x: 100, y: 700, width: 200, height: 50, contents: '' }]);
    };

    const removeAnnot = (idx: number) => {
      const next = annotList.filter((_, i) => i !== idx);
      updateAnnots(next.length ? next : [{ page: 1, annotation_type: 'Text', x: 100, y: 700, width: 200, height: 50, contents: '' }]);
    };

    const setField = (idx: number, key: string, val: string | number) => {
      const next = annotList.map((a, i) => (i === idx ? { ...a, [key]: val } : a));
      updateAnnots(next);
    };

    return (
      <SettingsPanel icon={MessageSquareText as React.ElementType} color="blue" title="注释设置">
        <div className="space-y-3">
          {annotList.map((a, i) => (
            <div key={i} className="p-3 bg-zinc-50 rounded-xl border border-zinc-100 space-y-2">
              <div className="flex items-center justify-between">
                <span className="text-[10px] font-bold text-zinc-500">注释 {i + 1}</span>
                <button onClick={() => removeAnnot(i)} className="p-1 text-zinc-400 hover:text-red-500 transition-colors">
                  <X className="w-3 h-3" />
                </button>
              </div>
              <div className="grid grid-cols-2 gap-2">
                <div className="space-y-0.5">
                  <span className="text-[9px] text-zinc-400">页码</span>
                  <input type="number" min={1} value={a.page}
                    className="w-full text-[10px] bg-white border border-zinc-200 rounded-lg py-1.5 px-2 focus:ring-2 focus:ring-blue-500"
                    onChange={(e) => setField(i, 'page', parseInt(e.target.value) || 1)} />
                </div>
                <div className="space-y-0.5">
                  <span className="text-[9px] text-zinc-400">类型</span>
                  <select value={a.annotation_type}
                    className="w-full text-[10px] bg-white border border-zinc-200 rounded-lg py-1.5 px-2 focus:ring-2 focus:ring-blue-500"
                    onChange={(e) => setField(i, 'annotation_type', e.target.value)}>
                    <option value="Text">文字批注</option>
                    <option value="Highlight">高亮</option>
                    <option value="Underline">下划线</option>
                    <option value="Square">矩形框</option>
                    <option value="Circle">椭圆框</option>
                  </select>
                </div>
                <div className="space-y-0.5">
                  <span className="text-[9px] text-zinc-400">X</span>
                  <input type="number" value={a.x}
                    className="w-full text-[10px] bg-white border border-zinc-200 rounded-lg py-1.5 px-2 focus:ring-2 focus:ring-blue-500"
                    onChange={(e) => setField(i, 'x', parseFloat(e.target.value) || 0)} />
                </div>
                <div className="space-y-0.5">
                  <span className="text-[9px] text-zinc-400">Y</span>
                  <input type="number" value={a.y}
                    className="w-full text-[10px] bg-white border border-zinc-200 rounded-lg py-1.5 px-2 focus:ring-2 focus:ring-blue-500"
                    onChange={(e) => setField(i, 'y', parseFloat(e.target.value) || 0)} />
                </div>
                <div className="space-y-0.5">
                  <span className="text-[9px] text-zinc-400">宽度</span>
                  <input type="number" min={1} value={a.width}
                    className="w-full text-[10px] bg-white border border-zinc-200 rounded-lg py-1.5 px-2 focus:ring-2 focus:ring-blue-500"
                    onChange={(e) => setField(i, 'width', parseFloat(e.target.value) || 1)} />
                </div>
                <div className="space-y-0.5">
                  <span className="text-[9px] text-zinc-400">高度</span>
                  <input type="number" min={1} value={a.height}
                    className="w-full text-[10px] bg-white border border-zinc-200 rounded-lg py-1.5 px-2 focus:ring-2 focus:ring-blue-500"
                    onChange={(e) => setField(i, 'height', parseFloat(e.target.value) || 1)} />
                </div>
              </div>
              <div className="space-y-0.5">
                <span className="text-[9px] text-zinc-400">注释文字</span>
                <input type="text" value={a.contents} placeholder="输入注释文本"
                  className="w-full text-[10px] bg-white border border-zinc-200 rounded-lg py-1.5 px-2 focus:ring-2 focus:ring-blue-500"
                  onChange={(e) => setField(i, 'contents', e.target.value)} />
              </div>
            </div>
          ))}
          <button onClick={addAnnot}
            className="w-full py-1.5 text-xs text-blue-600 border border-dashed border-blue-200 rounded-lg hover:bg-blue-50 transition-colors">
            + 添加注释
          </button>
        </div>
        <p className="text-[10px] text-zinc-400 italic mt-2">
          设置每个注释的位置、类型和内容
        </p>
      </SettingsPanel>
    );
  };

  return (
    <motion.div
      initial={{ opacity: 0, x: 20 }}
      animate={{ opacity: 1, x: 0 }}
      exit={{ opacity: 0, x: -20 }}
      className="max-w-none mx-auto px-6 py-12"
    >
      <button
        onClick={onBack}
        className="flex items-center gap-2 text-zinc-500 hover:text-zinc-900 transition-colors mb-8 group"
      >
        <ArrowLeft className="w-4 h-4 transition-transform group-hover:-translate-x-1" />
        <span className="text-sm font-medium">返回工具列表</span>
      </button>

      <div className="grid grid-cols-1 lg:grid-cols-5 gap-8">
        {/* Left: Main Content */}
        <div className="lg:col-span-4 space-y-8">
          <header className="flex items-start gap-6">
            <div className="w-16 h-16 bg-blue-600 rounded-2xl flex items-center justify-center shadow-xl shadow-blue-100 flex-shrink-0">
              <Icon className="w-8 h-8 text-white" />
            </div>
            <div>
              <h1 className="text-3xl font-black text-zinc-900 mb-2">{tool.name}</h1>
              <p className="text-zinc-500 text-lg">{tool.description}</p>
            </div>
          </header>

          <AnimatePresence mode="wait">
            {isViewer ? (
              filePaths.length === 0 ? (
                <motion.div
                  key="select"
                  initial={{ opacity: 0 }}
                  animate={{ opacity: 1 }}
                  className="space-y-8"
                >
                  <div
                    className="relative border-2 border-dashed border-zinc-200 rounded-3xl p-12 text-center transition-all hover:border-zinc-300 hover:bg-zinc-50/50 cursor-pointer"
                    onClick={handleSelectFiles}
                  >
                    <div className="flex flex-col items-center">
                      <div className="w-16 h-16 bg-zinc-100 rounded-full flex items-center justify-center mb-4">
                        <Upload className="w-8 h-8 text-zinc-400" />
                      </div>
                      <h3 className="text-xl font-bold text-zinc-900 mb-2">选择 PDF 文件</h3>
                      <p className="text-zinc-400 text-sm">点击选择要预览的 PDF 文件</p>
                    </div>
                  </div>
                </motion.div>
              ) : (
                <motion.div
                  key="preview"
                  initial={{ opacity: 0 }}
                  animate={{ opacity: 1 }}
                  className="space-y-3"
                >
                  <div className="flex items-center justify-between bg-white rounded-2xl px-4 py-3 border border-zinc-100">
                    <div className="flex items-center gap-3 overflow-hidden">
                      <FileText className="w-5 h-5 text-blue-600 flex-shrink-0" />
                      <span className="text-sm font-medium text-zinc-700 truncate">
                        {fileNameFromPath(filePaths[0])}
                      </span>
                    </div>
                    <button
                      onClick={() => setFilePaths([])}
                      className="text-xs text-blue-600 hover:text-blue-700 hover:underline whitespace-nowrap"
                    >
                      选择其他文件
                    </button>
                  </div>
                  <div
                    className="rounded-2xl overflow-hidden border border-zinc-200 bg-zinc-800"
                    style={{ height: '78vh' }}
                  >
                    <PdfPreview filePath={filePaths[0]} />
                  </div>
                </motion.div>
              )
            ) : tool.id === 'rotate' && filePaths.length > 0 && !isCompleted ? (
              <motion.div
                key="rotate-preview"
                initial={{ opacity: 0 }}
                animate={{ opacity: 1 }}
                className="space-y-6"
              >
                {/* File info bar */}
                <div className="flex items-center justify-between bg-white rounded-2xl px-4 py-3 border border-zinc-100">
                  <div className="flex items-center gap-3 overflow-hidden">
                    <FileText className="w-5 h-5 text-blue-600 flex-shrink-0" />
                    <span className="text-sm font-medium text-zinc-700 truncate">
                      {fileNameFromPath(filePaths[0])}
                    </span>
                  </div>
                  <button
                    onClick={() => { setFilePaths([]); setRotateTotalPages(0); }}
                    className="text-xs text-blue-600 hover:text-blue-700 hover:underline whitespace-nowrap"
                  >
                    选择其他文件
                  </button>
                </div>

                {/* Rotation controls toolbar */}
                <div className="flex flex-wrap items-center gap-3 bg-white rounded-2xl px-4 py-3 border border-zinc-100">
                  {/* Page indicator — updates via scroll */}
                  <div className="flex items-center gap-2">
                    <span className="text-xs font-bold text-zinc-700 min-w-[60px] text-center select-none">
                      <span className="text-zinc-900">{rotatePage}</span>
                      <span className="text-zinc-400"> / {rotateTotalPages}</span>
                    </span>
                  </div>

                  <div className="w-px h-6 bg-zinc-200" />

                  {/* Per-page rotation */}
                  <div className="flex items-center gap-2">
                    <span className="text-[10px] text-zinc-400 mr-1">当前页</span>
                    <button
                      onClick={() => setRotatePageRots((prev) => ({
                        ...prev,
                        [rotatePage]: ((prev[rotatePage] || 0) - 90 + 360) % 360,
                      }))}
                      className="flex items-center gap-1.5 px-3 py-1.5 bg-zinc-50 hover:bg-zinc-100 rounded-xl text-xs font-medium text-zinc-700 transition-colors"
                    >
                      <RotateCcw className="w-3.5 h-3.5" />
                      左旋
                    </button>
                    <button
                      onClick={() => setRotatePageRots((prev) => ({
                        ...prev,
                        [rotatePage]: ((prev[rotatePage] || 0) + 90) % 360,
                      }))}
                      className="flex items-center gap-1.5 px-3 py-1.5 bg-zinc-50 hover:bg-zinc-100 rounded-xl text-xs font-medium text-zinc-700 transition-colors"
                    >
                      <RotateCw className="w-3.5 h-3.5" />
                      右旋
                    </button>
                    {rotatePageRots[rotatePage] ? (
                      <button
                        onClick={() => setRotatePageRots((prev) => {
                          const next = { ...prev };
                          delete next[rotatePage];
                          return next;
                        })}
                        className="p-1.5 text-zinc-400 hover:text-red-500 transition-colors"
                        title="重置当前页旋转"
                      >
                        <X className="w-3.5 h-3.5" />
                      </button>
                    ) : null}
                  </div>

                  <div className="w-px h-6 bg-zinc-200" />

                  {/* Document rotation dropdown */}
                  <div className="flex items-center gap-2">
                    <Rotate3D className="w-4 h-4 text-zinc-400" />
                    <select
                      value={docRotationAngle}
                      onChange={(e) => setDocRotationAngle(parseInt(e.target.value))}
                      className="text-xs bg-zinc-50 border border-zinc-200 rounded-lg py-1.5 px-3 focus:ring-2 focus:ring-blue-500"
                    >
                      <option value={90}>文档右旋转</option>
                      <option value={-90}>文档左旋转</option>
                    </select>
                  </div>
                </div>

                {/* PDF preview */}
                <div
                  className="rounded-2xl overflow-hidden border border-zinc-200 bg-zinc-800"
                  style={{ height: '60vh' }}
                >
                  <PdfPreview
                    filePath={filePaths[0]}
                    pageRotations={rotatePageRots}
                    onActivePageChange={(p) => setRotatePage(p)}
                  />
                </div>

                {/* Error */}
                {error && (
                  <div className="p-4 bg-red-50 border border-red-100 rounded-2xl text-red-700 text-sm">
                    {error}
                  </div>
                )}

                {/* Process button */}
                <button
                  disabled={isProcessing}
                  onClick={handleProcess}
                  className={`w-full py-4 rounded-2xl font-bold text-lg shadow-xl transition-all flex items-center justify-center gap-3 ${
                    !isProcessing
                      ? 'bg-zinc-900 text-white hover:bg-zinc-800 shadow-zinc-200'
                      : 'bg-zinc-100 text-zinc-400 cursor-not-allowed'
                  }`}
                >
                  {isProcessing ? (
                    <>
                      <div className="w-5 h-5 border-2 border-white/30 border-t-white rounded-full animate-spin" />
                      正在处理...
                    </>
                  ) : (
                    <>
                      <RotateCw className="w-5 h-5" />
                      开始旋转文档
                    </>
                  )}
                </button>
              </motion.div>
            ) : !isCompleted ? (
              <motion.div
                key="processing"
                initial={{ opacity: 0 }}
                animate={{ opacity: 1 }}
                exit={{ opacity: 0 }}
                className="space-y-8"
              >
                {/* Settings */}
                {renderSpecificSettings()}

                {/* File Selection */}
                {!isPwdGen && !isQrGen && !isWebToPdf && (
                  <div
                    className="relative border-2 border-dashed border-zinc-200 rounded-3xl p-12 text-center transition-all hover:border-zinc-300 hover:bg-zinc-50/50 cursor-pointer"
                    onClick={handleSelectFiles}
                  >
                    <div className="flex flex-col items-center">
                      <div className="w-16 h-16 bg-zinc-100 rounded-full flex items-center justify-center mb-4">
                        <Upload className="w-8 h-8 text-zinc-400" />
                      </div>
                      <h3 className="text-xl font-bold text-zinc-900 mb-2">
                        {filePaths.length > 0 ? '添加更多文件' : '选择文件'}
                      </h3>
                      <p className="text-zinc-400 text-sm">点击选择本地文件</p>
                    </div>
                  </div>
                )}

                {/* File List */}
                {!isPwdGen && !isQrGen && !isWebToPdf && filePaths.length > 0 && (
                  <motion.div
                    initial={{ opacity: 0, y: 10 }}
                    animate={{ opacity: 1, y: 0 }}
                    className="space-y-3"
                  >
                    <div className="flex items-center justify-between px-2">
                      <span className="text-sm font-bold text-zinc-900">
                        已选文件 ({filePaths.length})
                      </span>
                      <button
                        onClick={() => setFilePaths([])}
                        className="text-xs text-red-500 hover:underline"
                      >
                        清空全部
                      </button>
                    </div>
                    <div className="grid grid-cols-1 gap-2">
                      {filePaths.map((fp, idx) => (
                        <div
                          key={idx}
                          className="flex items-center justify-between p-3 bg-white border border-zinc-100 rounded-xl shadow-sm"
                        >
                          <div className="flex items-center gap-3 overflow-hidden">
                            <div className="w-8 h-8 bg-blue-50 rounded-lg flex items-center justify-center flex-shrink-0">
                              <FileText className="w-4 h-4 text-blue-600" />
                            </div>
                            <span
                              className="text-sm font-medium text-zinc-900 truncate"
                              title={fp}
                            >
                              {fileNameFromPath(fp)}
                            </span>
                          </div>
                          <button
                            onClick={() => removeFile(idx)}
                            className="p-1 text-zinc-400 hover:text-red-500 transition-colors flex-shrink-0"
                          >
                            <X className="w-4 h-4" />
                          </button>
                        </div>
                      ))}
                    </div>
                  </motion.div>
                )}

                {/* Error Message */}
                {error && (
                  <div className="p-4 bg-red-50 border border-red-100 rounded-2xl text-red-700 text-sm">
                    {error}
                  </div>
                )}

                {/* Process Button */}
                <button
                  disabled={(filePaths.length === 0 && !isPwdGen && !isQrGen && !isWebToPdf) || isProcessing}
                  onClick={handleProcess}
                  className={`w-full py-4 rounded-2xl font-bold text-lg shadow-xl transition-all flex items-center justify-center gap-3 ${
                    (filePaths.length > 0 || isPwdGen || isQrGen || isWebToPdf) && !isProcessing
                      ? 'bg-zinc-900 text-white hover:bg-zinc-800 shadow-zinc-200'
                      : 'bg-zinc-100 text-zinc-400 cursor-not-allowed'
                  }`}
                >
                  {isProcessing ? (
                    <>
                      <div className="w-5 h-5 border-2 border-white/30 border-t-white rounded-full animate-spin" />
                      正在处理...
                    </>
                  ) : (
                    <>
                      <span className="w-5 h-5 inline-flex items-center justify-center">&#9889;</span>
                      开始{tool.name}
                    </>
                  )}
                </button>
              </motion.div>
            ) : (
              <motion.div
                key="completed"
                initial={{ opacity: 0 }}
                animate={{ opacity: 1 }}
                className="space-y-4"
              >
                <div className="flex items-center gap-3 mb-2">
                  <CheckCircle2 className="w-5 h-5 text-emerald-500" />
                  <span className="text-sm font-bold text-emerald-700">处理完成</span>
                </div>

                {/* 分割工具：主预览 + 文件轮播 */}
                {tool.id === 'split' && splitResult ? (
                  <>
                    <div className="rounded-2xl overflow-hidden border border-zinc-200 bg-zinc-800">
                      <PdfPreview filePath={resultPath} />
                    </div>

                    {/* 横向文件卡片轮播 */}
                    <div className="relative">
                      <div className="flex gap-3 overflow-x-auto pb-2 scrollbar-thin scrollbar-thumb-zinc-300 scrollbar-track-transparent">
                        {splitResult.files.map((f, idx) => (
                          <button
                            key={idx}
                            onClick={() => selectSplitFile(idx)}
                            className={`flex-shrink-0 w-36 p-3 rounded-xl border-2 transition-all text-left ${
                              idx === selectedSplitFileIdx
                                ? 'border-indigo-500 bg-indigo-50 shadow-md'
                                : 'border-zinc-200 bg-white hover:border-zinc-300 hover:shadow-sm'
                            }`}
                          >
                            <div className="flex flex-col items-center gap-2">
                              <div className={`w-10 h-10 rounded-xl flex items-center justify-center ${
                                idx === selectedSplitFileIdx ? 'bg-indigo-100' : 'bg-zinc-100'
                              }`}>
                                <FileText className={`w-5 h-5 ${
                                  idx === selectedSplitFileIdx ? 'text-indigo-600' : 'text-zinc-500'
                                }`} />
                              </div>
                              <span className={`text-xs font-bold truncate w-full text-center ${
                                idx === selectedSplitFileIdx ? 'text-indigo-700' : 'text-zinc-700'
                              }`}>
                                {f.name}
                              </span>
                              <span className="text-[10px] text-zinc-400">{f.pages} 页</span>
                            </div>
                          </button>
                        ))}
                      </div>
                    </div>
                  </>
                ) : isPwdGen ? (
                  <div className="bg-white rounded-2xl border border-zinc-200 p-8">
                    <div className="text-center space-y-4">
                      <Key className="w-12 h-12 text-purple-500 mx-auto" />
                      <h3 className="text-lg font-bold text-zinc-900">生成的密码</h3>
                      <div className="bg-zinc-50 rounded-xl p-4 border border-zinc-200">
                        <p className="text-2xl font-mono font-bold text-zinc-900 tracking-wider select-all break-all">
                          {pwdResult}
                        </p>
                      </div>
                      <button
                        onClick={() => {
                          navigator.clipboard.writeText(pwdResult);
                        }}
                        className="px-6 py-2.5 bg-purple-600 text-white rounded-xl font-bold text-sm hover:bg-purple-700 transition-colors shadow-md"
                      >
                        复制密码
                      </button>
                    </div>
                  </div>
                ) : isQrGen ? (
                  <div className="bg-white rounded-2xl border border-zinc-200 p-8">
                    <div className="text-center space-y-4">
                      <QrCode className="w-16 h-16 text-purple-500 mx-auto" />
                      <h3 className="text-lg font-bold text-zinc-900">二维码已生成</h3>
                      <div className="bg-zinc-50 rounded-xl p-4 border border-zinc-200">
                        <p className="text-sm text-zinc-400 mb-2">编码内容</p>
                        <p className="text-base font-medium text-zinc-900 select-all break-all">
                          {(settings.qrText as string) || 'https://example.com'}
                        </p>
                      </div>
                      <p className="text-xs text-zinc-400">
                        点击下方「打开文件」查看生成的二维码图片
                      </p>
                    </div>
                  </div>
                ) : tool.id === 'pdf-to-img' ? (
                  <div className="bg-white rounded-2xl border border-zinc-200 p-8">
                    <div className="text-center space-y-4">
                      <FileImage className="w-12 h-12 text-amber-500 mx-auto" />
                      <h3 className="text-lg font-bold text-zinc-900">图片导出完成</h3>
                      <div className="bg-amber-50 rounded-xl p-4 border border-amber-100">
                        <p className="text-3xl font-bold text-amber-700">{imageCount}</p>
                        <p className="text-sm text-amber-600 mt-1">张图片已生成</p>
                      </div>
                      <p className="text-xs text-zinc-400">
                        点击下方「打开所在文件夹」查看所有导出的图片
                      </p>
                    </div>
                  </div>
                ) : (
                  <div
                    className="rounded-2xl overflow-hidden border border-zinc-200 bg-zinc-800"
                    style={{ height: '78vh' }}
                  >
                    <PdfPreview filePath={resultPath} />
                  </div>
                )}
              </motion.div>
            )}
          </AnimatePresence>
        </div>

        {/* Right: Sidebar */}
        <div className="space-y-6 lg:flex lg:flex-col lg:justify-end">
          {/* 隐私说明 — 始终置顶 */}
          <div className="bg-zinc-900 rounded-3xl p-6 text-white overflow-hidden relative">
            <div className="absolute -right-4 -bottom-4 w-24 h-24 bg-white/5 rounded-full blur-2xl" />
            <h4 className="font-bold text-sm mb-4 flex items-center gap-2">
              <ShieldCheck className="w-4 h-4 text-emerald-400" />
              隐私优先
            </h4>
            <p className="text-xs text-zinc-400 leading-relaxed mb-4">
              所有 PDF 处理均在本地完成，无需联网，文件不会离开您的电脑。
            </p>
            <div className="flex items-center gap-2 text-[10px] font-bold text-zinc-500 uppercase tracking-widest">
              <div className="w-2 h-2 rounded-full bg-emerald-500" />
              纯本地离线处理
            </div>
          </div>

          {isCompleted ? (
            <motion.div
              initial={{ opacity: 0, y: 10 }}
              animate={{ opacity: 1, y: 0 }}
              className="bg-white rounded-3xl p-5 border border-emerald-100 shadow-lg shadow-emerald-100/30 space-y-3"
            >
              <div className="flex items-center gap-2 pb-2 border-b border-emerald-50">
                <CheckCircle2 className="w-4 h-4 text-emerald-500" />
                <span className="text-sm font-bold text-emerald-800">处理完成</span>
              </div>
              {!isPwdGen && (
                <button
                  onClick={handleOpenFile}
                  className="w-full py-3 bg-emerald-600 text-white rounded-2xl font-bold flex items-center justify-center gap-3 shadow-md hover:bg-emerald-700 transition-all"
                >
                  <Download className="w-5 h-5" />
                  打开文件
                </button>
              )}
              {!isPwdGen && (
                <button
                  onClick={handleSaveAs}
                  className="w-full py-3 bg-emerald-500 text-white rounded-2xl font-bold flex items-center justify-center gap-3 shadow-md hover:bg-emerald-600 transition-all"
                >
                  <Save className="w-5 h-5" />
                  另存为
                </button>
              )}
              {!isPwdGen && (
                <button
                  onClick={handleOpenFolder}
                  className="w-full py-3 bg-white text-emerald-700 rounded-2xl font-bold flex items-center justify-center gap-3 border-2 border-emerald-200 hover:bg-emerald-50 transition-all"
                >
                  <FolderOpen className="w-5 h-5" />
                  {splitResult ? '打开输出文件夹' : '打开所在文件夹'}
                </button>
              )}
              <button
                onClick={handleReset}
                className="w-full py-3 bg-white text-zinc-500 rounded-2xl font-bold border-2 border-zinc-200 hover:bg-zinc-50 transition-all"
              >
                再来一次
              </button>
            </motion.div>
          ) : (
            <div className="glass-card rounded-3xl p-6 space-y-6">
              <h4 className="font-bold text-zinc-900 flex items-center gap-2">
                <Settings2 className="w-4 h-4 text-zinc-400" />
                常见问题
              </h4>
              <div className="space-y-4">
                {[
                  { q: '数据安全吗？', a: '采用纯本地处理技术，文件不会离开您的电脑。基于 Rust + Tauri 构建，完全离线运行。' },
                  { q: '有限制吗？', a: '100% 免费开源，无文件大小限制（受系统内存限制），支持批量处理。' },
                  { q: '支持哪些格式？', a: '深度优化了 PDF 及其相关文档格式的互转与处理。' },
                ].map((item, idx) => (
                  <div key={idx} className="space-y-1">
                    <p className="text-sm font-bold text-zinc-800">{item.q}</p>
                    <p className="text-xs text-zinc-500 leading-relaxed">{item.a}</p>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      </div>
    </motion.div>
  );
};

// ─── Settings Panel Component ───

function SettingsPanel({
  icon: Icon,
  color,
  title,
  children,
}: {
  icon: React.ElementType;
  color: string;
  title: string;
  children: React.ReactNode;
}) {
  const colorMap: Record<string, string> = {
    blue: 'text-blue-500',
    indigo: 'text-indigo-500',
    emerald: 'text-emerald-500',
    rose: 'text-rose-500',
    red: 'text-red-500',
    orange: 'text-orange-500',
  };
  return (
    <div className="bg-white border border-zinc-100 rounded-2xl p-6 shadow-sm">
      <h4 className="font-bold text-zinc-900 mb-4 flex items-center gap-2 text-sm">
        <Icon className={`w-4 h-4 ${colorMap[color] || 'text-zinc-500'}`} />
        {title}
      </h4>
      {children}
    </div>
  );
}
