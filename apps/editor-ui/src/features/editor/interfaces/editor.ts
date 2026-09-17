export interface IUpload {
  id: string;
  name: string;
  originalName: string;
  fileId: string;
  userId?: string;
  previewUrl: string;
  url: string;
  previewData?: string;
}
export interface User {
  id: string;
  email: string;
  avatar: string;
  username: string;
  provider: "github";
}
/**
 * UI view-model for one selectable font style within a family.
 * Derived from engine FontData — never persisted, never dispatched.
 */
export interface IFont {
  family: string;
  fullName: string;
  postScriptName: string;
  url?: string;
  preview?: string;
  category?: string;
}

/**
 * UI view-model grouping of styles under one family.
 * Derived from engine FontData via groupFontFamilies() — never stored.
 */
export interface ICompactFont {
  family: string;
  styles: IFont[];
  default: IFont;
  name?: string;
}

export type IPropertyType = "textContent" | "fontSize" | "color";

/**
 * Width / height
 */
export type Ratio = number;

export type Area = [x: number, y: number, width: number, height: number];

export interface Voice {
  id: string;
  name: string;
  accent: string;
  gender: string;
  age: string;
  descriptive: string;
  useCase: string;
  category: string;
  language: string;
  locale: string | null;
  description: string;
  previewUrl: string;
}

// Avatar interface
export interface Avatar {
  id: string;
  name: string;
  gender: string;
  previewImageUrl: string;
  previewVideoUrl: string;
}

// Tab configuration interface
export interface TabConfig {
  name: string;
  value: string;
  icon: React.ComponentType<{ className?: string }>;
  content: React.ReactNode;
}

// Filter state interfaces
export interface VoiceFilters {
  language: string;
  gender: string;
}

export interface AvatarFilters {
  gender: string;
}
