declare module "canvas" {
  export function createCanvas(width: number, height: number): any;
  export function registerFont(path: string, options: { family: string; weight?: string; style?: string }): void;
  export class Canvas {}
  export class Image {}
}
