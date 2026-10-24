export interface FontCatalogItem {
  id?: string;
  family: string;
  fullName: string;
  postScriptName: string;
  preview?: string;
  style?: string;
  url?: string;
  category?: string;
  createdAt?: string;
  updatedAt?: string;
  userId?: string | null;
}
