declare module 'pdfjs-dist/web/pdf_viewer' {
  import { PDFPageProxy, PageViewport } from 'pdfjs-dist';

  interface TextLayerBuilderOptions {
    pdfPage: PDFPageProxy;
    highlighter?: any;
    accessibilityManager?: any;
    enablePermissions?: boolean;
    onAppend?: (() => void) | null;
    abortSignal?: AbortSignal | null;
  }

  interface TextLayerBuilderRenderOptions {
    viewport: PageViewport;
    images?: any;
    textContentParams?: any;
  }

  export class TextLayerBuilder {
    constructor(options: TextLayerBuilderOptions);
    div: HTMLDivElement;
    render(options: TextLayerBuilderRenderOptions): Promise<void>;
    hide(): void;
    show(): void;
    cancel(): void;
  }
}
