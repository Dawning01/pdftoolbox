import React, { useState, useMemo, useRef } from 'react';
import { motion, AnimatePresence } from 'motion/react';
import { 
  Search, 
  ChevronRight, 
  LayoutGrid, 
  FileText, 
  Scissors, 
  Shrink, 
  Signature, 
  Lock, 
  Unlock, 
  RotateCw, 
  Trash2, 
  FileUp, 
  FilePlus, 
  Table, 
  Presentation, 
  Image as ImageIcon, 
  Globe, 
  Terminal, 
  FileImage, 
  Code, 
  BookOpen, 
  Layers, 
  ScanText, 
  ShieldHalf, 
  ListOrdered, 
  SplitSquareHorizontal, 
  Eraser, 
  LayoutPanelTop, 
  Video, 
  Mic, 
  Music, 
  MonitorPlay, 
  Languages, 
  Type, 
  UserCircle, 
  Scan,
  Filter,
  ArrowRight,
  Merge,
  Codepen,
  FileEdit,
  Github,
  Zap,
  EyeOff,
  Maximize,
  MessageSquareText,
  HeartPulse,
  Edit3,
  Layout,
  Grid3X3,
  StretchHorizontal,
  BookOpenCheck,
  FileCode,
  FileStack,
  FileType,
  Book,
  Archive,
  Calculator,
  Camera,
  Contact,
  QrCode,
  Key,
  Info,
  Bookmark,
  Eye,
  ImageUp,
  Replace
} from 'lucide-react';
import { Tool, ToolboxConfig } from './types';
import CONFIG_DATA from './toolbox-config.json';
import { ToolDetailView } from './ToolDetailView';

const CONFIG = CONFIG_DATA as ToolboxConfig;

const ICON_MAP: Record<string, React.ElementType> = {
  Merge, Scissors, Shrink, FileEdit, Signature, Lock, Unlock, RotateCw, Trash2, FileUp, 
  LayoutGrid, FilePlus, FileText, Table, Presentation, Image: ImageIcon, Globe, Terminal, 
  FileImage, Code, BookOpen, Layers, ScanText, ShieldHalf, ListOrdered, SplitSquareHorizontal, 
  Eraser, LayoutPanelTop, Video, Mic, Music, MonitorPlay, Languages, Type, UserCircle, 
  Scan, Codepen, Github, Zap, EyeOff, Maximize, MessageSquareText, HeartPulse, Edit3, Layout, 
  Grid3X3, StretchHorizontal, BookOpenCheck, FileCode, FileStack, FileType, Book, Archive, 
  Calculator, Camera, Contact, QrCode, Key, Info, Bookmark, Eye, ImageUp, Replace
};

export default function App() {
  const [searchQuery, setSearchQuery] = useState('');
  const [activeToolId, setActiveToolId] = useState<string | null>(null);
  const categoryRefs = useRef<Record<string, HTMLDivElement | null>>({});

  const categories = CONFIG.categories;
  const activeTool = useMemo(() => CONFIG.tools.find(t => t.id === activeToolId), [activeToolId]);

  const scrollToCategory = (catKey: string) => {
    const element = categoryRefs.current[catKey];
    if (element) {
      const navHeight = 120; // Corrected height for sticky headers
      const elementPosition = element.getBoundingClientRect().top + window.pageYOffset;
      window.scrollTo({
        top: elementPosition - navHeight,
        behavior: 'smooth'
      });
    }
  };

  const groupedTools = useMemo(() => {
    const result = {} as Record<string, Tool[]>;
    categories.forEach(cat => result[cat.key] = []);
    
    CONFIG.tools.forEach(tool => {
      // 暂停开发的工具不显示
      if (tool.status === 'paused') return;
      const matchesSearch = tool.name.toLowerCase().includes(searchQuery.toLowerCase()) ||
                            tool.description.toLowerCase().includes(searchQuery.toLowerCase());
      if (matchesSearch) {
        result[tool.category].push(tool);
      }
    });

    return result;
  }, [searchQuery]);

  const hasResults = Object.values(groupedTools).some((tools) => (tools as Tool[]).length > 0);

  return (
    <div className="min-h-screen pb-20">
      {/* Navigation Header */}
      <nav className="nav-blur sticky top-0 z-50">
        <div className="max-w-7xl mx-auto px-4 h-16 flex items-center justify-between">
          <div 
            className="flex items-center gap-2 cursor-pointer group"
            onClick={() => setActiveToolId(null)}
          >
            <div className="w-10 h-10 bg-blue-600 rounded-xl flex items-center justify-center shadow-lg shadow-blue-200 transition-transform group-hover:scale-110">
              <Layers className="text-white w-6 h-6" />
            </div>
            <span className="font-bold text-xl tracking-tight bg-clip-text text-transparent bg-gradient-to-r from-blue-600 to-indigo-600">
              PdfToolbox
            </span>
          </div>
          
          <div className="hidden lg:flex items-center gap-6">
            <a href="#" className="text-sm font-medium text-zinc-600 hover:text-blue-600 transition-colors">在线工具</a>
            <a href="#" className="text-sm font-medium text-zinc-600 hover:text-blue-600 transition-colors">桌面客户端</a>
            <a href="#" className="text-sm font-medium text-zinc-600 hover:text-blue-600 transition-colors">API 开放平台</a>
          </div>

          <div className="flex items-center gap-3">
            <div className="hidden sm:flex relative">
              <Search className="absolute left-3 top-1/2 -translate-y-1/2 w-4 h-4 text-zinc-400" />
              <input
                type="text"
                placeholder="搜索工具..."
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                className="pl-9 pr-4 py-2 bg-white border border-zinc-200 rounded-full text-sm focus:border-blue-500 focus:ring-4 focus:ring-blue-500/10 w-48 lg:w-72 transition-all duration-300 hover:border-zinc-300 hover:bg-zinc-50 outline-none"
              />
            </div>
            <div className="flex items-center gap-2">
              <a 
                href="https://github.com" 
                target="_blank" 
                rel="noreferrer"
                className="p-2 text-zinc-500 hover:text-zinc-900 hover:bg-zinc-100 rounded-full transition-all"
                title="GitHub 开源项目"
              >
                <Github className="w-5 h-5" />
              </a>
              <a 
                href="https://gitee.com" 
                target="_blank" 
                rel="noreferrer"
                className="p-2 text-zinc-500 hover:text-red-600 hover:bg-red-50 rounded-full transition-all flex items-center justify-center"
                title="Gitee 开源项目"
              >
                <div className="w-5 h-5 font-bold flex items-center justify-center text-sm">G</div>
              </a>
            </div>
          </div>
        </div>

        {/* Secondary Anchor Nav */}
        <AnimatePresence mode="wait">
          {!activeToolId && (
            <motion.div 
              key="anchor-nav"
              initial={{ height: 0, opacity: 0 }}
              animate={{ height: 'auto', opacity: 1 }}
              exit={{ height: 0, opacity: 0 }}
              className="border-t border-zinc-100 bg-white/50 overflow-x-auto no-scrollbar"
            >
              <div className="max-w-7xl mx-auto px-4 py-3 flex gap-2 min-w-max">
                {categories.map((cat) => (
                  <button
                    key={cat.key}
                    onClick={() => scrollToCategory(cat.key)}
                    className="px-4 py-1.5 rounded-full text-[13px] font-medium text-zinc-600 hover:bg-white hover:shadow-sm border border-transparent hover:border-zinc-200 transition-all flex items-center gap-2"
                  >
                    {cat.title}
                    {groupedTools[cat.key].length > 0 && (
                      <span className="inline-flex w-4 h-4 items-center justify-center bg-zinc-100 rounded text-[10px] text-zinc-400">
                        {groupedTools[cat.key].length}
                      </span>
                    )}
                  </button>
                ))}
              </div>
            </motion.div>
          )}
        </AnimatePresence>
      </nav>

      <AnimatePresence mode="wait">
        {!activeToolId ? (
          <motion.div
            key="home"
            initial={{ opacity: 0, y: 10 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -10 }}
          >
            {/* Hero Header */}
            {!searchQuery && (
              <header className="py-20 px-4 text-center">
                <motion.h1 
                  initial={{ opacity: 0, y: 10 }}
                  animate={{ opacity: 1, y: 0 }}
                  className="text-4xl md:text-6xl font-black text-zinc-900 mb-6 tracking-tighter"
                >
                  极简、高效、<span className="text-blue-600">即开即用</span>
                </motion.h1>
                <motion.p 
                  initial={{ opacity: 0, y: 10 }}
                  animate={{ opacity: 1, y: 0 }}
                  transition={{ delay: 0.1 }}
                  className="text-lg text-zinc-500 max-w-2xl mx-auto mb-8"
                >
                  聚合顶级工具箱核心能力，通过深度除重与逻辑整合，为您提供最纯粹的文档处理体验。数据本地处理，无需注册。
                </motion.p>
                <motion.div
                  initial={{ opacity: 0, scale: 0.9 }}
                  animate={{ opacity: 1, scale: 1 }}
                  className="inline-flex items-center gap-2 px-3 py-1 rounded-full bg-blue-50 text-blue-600 text-[10px] font-bold uppercase tracking-wider"
                >
                  <span className="flex h-2 w-2 rounded-full bg-blue-500 animate-pulse" />
                  100% 免费开源 · 纯净无广告 · 无需登录
                </motion.div>
              </header>
            )}

            {/* Main Content: Grouped Tools */}
            <main className="max-w-7xl mx-auto px-4 mt-8 space-y-20">
              {categories.map((cat) => {
                const tools = groupedTools[cat.key];
                if (tools.length === 0) return null;

                return (
                  <section 
                    key={cat.key} 
                    id={cat.key} 
                    ref={el => categoryRefs.current[cat.key] = el}
                    className="scroll-mt-40"
                  >
                    <div className="flex items-center gap-4 mb-8">
                      <div className={`p-2 rounded-lg ${
                        cat.key === 'BASICS' ? 'bg-blue-600' :
                        cat.key === 'PAGES' ? 'bg-indigo-600' :
                        cat.key === 'CONVERT_TO' ? 'bg-emerald-600' :
                        cat.key === 'CONVERT_FROM' ? 'bg-amber-600' :
                        cat.key === 'CREATION' ? 'bg-rose-600' :
                        'bg-purple-600'
                      }`}>
                        <LayoutGrid className="w-5 h-5 text-white" />
                      </div>
                      <h2 className="text-2xl font-bold text-zinc-900 tracking-tight">{cat.title}</h2>
                      <div className="flex-1 h-px bg-zinc-100" />
                    </div>

                    <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-6">
                      {tools.map((tool) => {
                        const Icon = ICON_MAP[tool.icon] || FileText;
                        const isPending = tool.status === 'pending';
                        
                        return (
                          <motion.div
                            key={tool.id}
                            whileHover={isPending ? {} : { y: -4 }}
                            onClick={() => {
                              if (!isPending) {
                                setActiveToolId(tool.id);
                                window.scrollTo({ top: 0, behavior: 'smooth' });
                              }
                            }}
                            className={`glass-card rounded-2xl p-6 group relative transition-all duration-300 ${
                              isPending ? 'opacity-60 grayscale cursor-not-allowed bg-zinc-50' : 'cursor-pointer'
                            }`}
                          >
                            {/* Tooltip for Pending Status */}
                            {isPending && (
                              <div className="absolute inset-0 z-10 flex items-center justify-center opacity-0 group-hover:opacity-100 transition-opacity bg-zinc-100/40 backdrop-blur-[1px] rounded-2xl pointer-events-none">
                                <span className="px-3 py-1 bg-zinc-900 text-white text-[10px] font-bold rounded-lg shadow-xl translate-y-2 group-hover:translate-y-0 transition-transform">
                                  功能待开发
                                </span>
                              </div>
                            )}

                            {!isPending && (
                              <div className="absolute top-4 right-4 opacity-0 group-hover:opacity-100 transition-opacity">
                                <ArrowRight className="w-4 h-4 text-zinc-400 group-hover:text-blue-500" />
                              </div>
                            )}
                            
                            <div className={`w-12 h-12 rounded-xl mb-5 flex items-center justify-center transition-all ${
                              !isPending ? 'group-hover:shadow-lg' : ''
                            } ${
                              tool.category === 'BASICS' ? (isPending ? 'bg-blue-100/50 text-blue-400' : 'bg-blue-50 text-blue-600 group-hover:bg-blue-600 group-hover:text-white') :
                              tool.category === 'PAGES' ? (isPending ? 'bg-indigo-100/50 text-indigo-400' : 'bg-indigo-50 text-indigo-600 group-hover:bg-indigo-600 group-hover:text-white') :
                              tool.category === 'CONVERT_TO' ? (isPending ? 'bg-emerald-100/50 text-emerald-400' : 'bg-emerald-50 text-emerald-600 group-hover:bg-emerald-600 group-hover:text-white') :
                              tool.category === 'CONVERT_FROM' ? (isPending ? 'bg-amber-100/50 text-amber-400' : 'bg-amber-50 text-amber-600 group-hover:bg-amber-600 group-hover:text-white') :
                              tool.category === 'CREATION' ? (isPending ? 'bg-rose-100/50 text-rose-400' : 'bg-rose-50 text-rose-600 group-hover:bg-rose-600 group-hover:text-white') :
                              (isPending ? 'bg-purple-100/50 text-purple-400' : 'bg-purple-50 text-purple-600 group-hover:bg-purple-600 group-hover:text-white')
                            }`}>
                              <Icon className="w-6 h-6" />
                            </div>
                            
                            <h3 className="font-bold text-zinc-900 mb-2 truncate pr-6" title={tool.name}>{tool.name}</h3>
                            <p className="text-zinc-500 text-sm leading-relaxed line-clamp-2">{tool.description}</p>
                          </motion.div>
                        );
                      })}
                    </div>
                  </section>
                );
              })}

              {!hasResults && (
                <div className="py-40 text-center">
                  <div className="inline-flex p-4 rounded-full bg-zinc-50 mb-4">
                    <Search className="w-8 h-8 text-zinc-300" />
                  </div>
                  <h3 className="text-lg font-bold text-zinc-900 mb-1">找不到相关工具</h3>
                  <p className="text-zinc-500">换个词试试，或者检查拼写是否正确。</p>
                </div>
              )}
            </main>
          </motion.div>
        ) : (
          <ToolDetailView 
            tool={activeTool!} 
            onBack={() => setActiveToolId(null)} 
            iconMap={ICON_MAP}
          />
        )}
      </AnimatePresence>

      {/* Footer */}
      <footer className="mt-40 border-t border-zinc-200 py-12 bg-zinc-50/50">
        <div className="max-w-7xl mx-auto px-4 flex flex-col md:flex-row justify-between items-center gap-8">
          <div className="flex items-center gap-2">
            <div className="w-6 h-6 bg-zinc-400 rounded flex items-center justify-center">
              <Layers className="text-white w-4 h-4" />
            </div>
            <span className="font-bold text-sm text-zinc-600 uppercase tracking-widest">OmniToolbox</span>
          </div>
          <p className="text-zinc-400 text-sm">极致精简的生产力工具集 • 2026</p>
          <div className="flex gap-6">
            <a href="#" className="text-zinc-400 hover:text-blue-600 transition-colors">微博</a>
            <a href="#" className="text-zinc-400 hover:text-blue-600 transition-colors">推特</a>
            <a href="#" className="text-zinc-400 hover:text-blue-600 transition-colors">GitHub</a>
          </div>
        </div>
      </footer>
    </div>
  );
}
