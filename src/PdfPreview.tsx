import { useEffect, useRef } from 'react';
import { getDocument, GlobalWorkerOptions, PDFDocumentProxy } from 'pdfjs-dist';
import { TextLayerBuilder } from 'pdfjs-dist/web/pdf_viewer';
import 'pdfjs-dist/web/pdf_viewer.css';
import { invoke } from '@tauri-apps/api/core';

interface Props {
  filePath: string;
  /** "scroll" = show all pages (default), "single" = show one page at a time */
  mode?: 'scroll' | 'single';
  /** Current page index (1-based), only used in single mode */
  currentPage?: number;
  /** Per-page CSS rotation in degrees: { [pageNumber]: 0 | 90 | 180 | 270 } */
  pageRotations?: Record<number, number>;
  /** Fired when the active (most visible) page changes in scroll mode */
  onActivePageChange?: (page: number) => void;
}

export default function PdfPreview({ filePath, mode = 'scroll', currentPage = 1, pageRotations = {}, onActivePageChange }: Props) {
  const containerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let cancelled = false;

    const load = async () => {
      const workerUrl = new URL(
        'pdfjs-dist/build/pdf.worker.min.mjs',
        import.meta.url,
      ).toString();
      GlobalWorkerOptions.workerSrc = workerUrl;

      const b64 = await invoke<string>('read_pdf_bytes', { path: filePath });

      const binary = atob(b64);
      const len = binary.length;
      const bytes = new Uint8Array(len);
      for (let i = 0; i < len; i++) {
        bytes[i] = binary.charCodeAt(i);
      }

      const pdf: PDFDocumentProxy = await getDocument({ data: bytes }).promise;

      if (cancelled || !containerRef.current) {
        pdf.destroy();
        return;
      }

      const container = containerRef.current;
      container.innerHTML = '';

      const pagesToRender = mode === 'single' ? [currentPage] : Array.from({ length: pdf.numPages }, (_, i) => i + 1);

      const pageWrappers: HTMLElement[] = [];

      for (const i of pagesToRender) {
        const page = await pdf.getPage(i);
        const unscaled = page.getViewport({ scale: 1 });
        const containerWidth = container.clientWidth - 32;
        const fitScale = containerWidth / unscaled.width;
        const scale = Math.min(fitScale, 2);
        const viewport = page.getViewport({ scale });

        const rot = pageRotations[i] || 0;
        const swapped = rot === 90 || rot === 270;
        const displayW = swapped ? viewport.height : viewport.width;
        const displayH = swapped ? viewport.width : viewport.height;

        const wrapper = document.createElement('div');
        wrapper.className = 'pdf-page-wrapper';
        wrapper.dataset.pageNumber = String(i);
        wrapper.style.width = `${displayW}px`;
        wrapper.style.height = `${displayH}px`;
        wrapper.style.margin = '0 auto 16px';
        wrapper.style.position = 'relative';
        wrapper.style.boxShadow = '0 4px 24px rgba(0,0,0,0.3)';
        wrapper.style.overflow = 'hidden';

        const canvasWrapper = document.createElement('div');
        canvasWrapper.style.position = 'absolute';
        canvasWrapper.style.top = '50%';
        canvasWrapper.style.left = '50%';
        canvasWrapper.style.transform = `translate(-50%, -50%) rotate(${rot}deg)`;
        canvasWrapper.style.transformOrigin = 'center center';

        const canvas = document.createElement('canvas');
        canvas.width = viewport.width;
        canvas.height = viewport.height;
        await page.render({ canvas, viewport }).promise;
        canvasWrapper.appendChild(canvas);

        wrapper.appendChild(canvasWrapper);

        const textLayer = new TextLayerBuilder({ pdfPage: page });
        await textLayer.render({ viewport });
        textLayer.div.style.width = `${viewport.width}px`;
        textLayer.div.style.height = `${viewport.height}px`;
        textLayer.div.style.position = 'absolute';
        textLayer.div.style.top = '50%';
        textLayer.div.style.left = '50%';
        textLayer.div.style.transform = `translate(-50%, -50%) rotate(${rot}deg)`;
        textLayer.div.style.transformOrigin = 'center center';
        wrapper.appendChild(textLayer.div);

        container.appendChild(wrapper);
        pageWrappers.push(wrapper);
      }

      pdf.destroy();

      // Set up IntersectionObserver to track the active page in scroll mode
      if (mode === 'scroll' && onActivePageChange && pageWrappers.length > 1) {
        const observer = new IntersectionObserver(
          (entries) => {
            // Find the page with the highest intersection ratio
            let best: { page: number; ratio: number } | null = null;
            for (const entry of entries) {
              const pn = parseInt((entry.target as HTMLElement).dataset.pageNumber || '0');
              if (pn > 0 && entry.intersectionRatio > (best?.ratio || 0)) {
                best = { page: pn, ratio: entry.intersectionRatio };
              }
            }
            if (best && best.ratio > 0) {
              onActivePageChange(best.page);
            }
          },
          { threshold: [0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0] }
        );
        for (const w of pageWrappers) {
          observer.observe(w);
        }
      }
    };

    load().catch((err) => {
      if (containerRef.current) {
        containerRef.current.innerHTML = `<div class="p-8 text-center text-red-400 text-sm">加载失败: ${err}</div>`;
      }
    });

    return () => {
      cancelled = true;
    };
  }, [filePath, mode, currentPage, pageRotations, onActivePageChange]);

  return (
    <div
      ref={containerRef}
      className="flex flex-col items-center overflow-auto"
      style={{ height: '100%', minHeight: '500px', background: '#3f3f46' }}
    />
  );
}
