export interface Tool {
  id: string;
  name: string;
  description: string;
  category: string;
  icon: string; // Lucide icon name
  status?: 'active' | 'pending' | 'paused';
}

export interface Category {
  key: string;
  title: string;
}

export interface ToolboxConfig {
  categories: Category[];
  tools: Tool[];
}
