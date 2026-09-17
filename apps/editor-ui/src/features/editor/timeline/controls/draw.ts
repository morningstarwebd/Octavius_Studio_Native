export const util = {
  degreesToRadians: (degrees: number) => degrees * (Math.PI / 180)
};

interface FabricObject {
  angle: number;
  height: number;
}

export function drawVerticalLine(
  ctx: CanvasRenderingContext2D,
  left: number,
  top: number,
  _: {},
  fabricObject: FabricObject
) {
  const cSize = 12;
  const cSizeBy2 = cSize / 2;

  ctx.save();
  ctx.translate(left, top);
  ctx.rotate(util.degreesToRadians(90 + fabricObject.angle));

  // Draw the yellow outline
  ctx.lineWidth = 6; // Total width for the outline (4 + 2)
  ctx.lineCap = "round";
  ctx.strokeStyle = "white"; // Yellow color for the outline
  ctx.beginPath();
  ctx.moveTo(-cSizeBy2, 0);
  ctx.lineTo(cSizeBy2, 0);
  ctx.stroke();

  // Draw the main line
  ctx.lineWidth = 4; // Width of the main line
  ctx.strokeStyle = "black"; // Color of the main line
  ctx.beginPath();
  ctx.moveTo(-cSizeBy2, 0);
  ctx.lineTo(cSizeBy2, 0);
  ctx.stroke();

  ctx.restore();
}

export function drawVerticalLeftIcon(
  ctx: CanvasRenderingContext2D,
  left: number,
  top: number,
  styleOverride: any,
  fabricObject: FabricObject
) {
  const width = 10; // Rectangle width
  const height = fabricObject.height;
  const leftBorderRadius = 0; // Sharp corners

  ctx.save(); // Save canvas state
  ctx.translate(left + 6, top);
  ctx.rotate(util.degreesToRadians(fabricObject.angle));

  // Draw the rectangle with sharp corners
  ctx.fillStyle = "rgba(255,255,255, 1)";
  ctx.beginPath();
  ctx.rect(-width / 2, -height / 2, width, height);
  ctx.fill();

  // Draw a single rounded line, centered horizontally within the rectangle
  const lineWidth = 2.5;
  const lineHeight = 16;
  const lineRadius = lineWidth / 2;
  ctx.fillStyle = "#333"; // Line color

  // Draw the rounded line using rounded rectangle
  ctx.beginPath();
  ctx.roundRect(
    -lineWidth / 2,
    -lineHeight / 2,
    lineWidth,
    lineHeight,
    lineRadius
  );
  ctx.fill();
  ctx.restore();
}

export function drawVerticalRightIcon(
  ctx: CanvasRenderingContext2D,
  left: number,
  top: number,
  styleOverride: any,
  fabricObject: FabricObject
) {
  const width = 10; // Rectangle width (increased by 1)
  const height = fabricObject.height;
  const rightBorderRadius = 0; // Sharp corners

  ctx.save(); // Save canvas state
  ctx.translate(left - 6, top);
  ctx.rotate(util.degreesToRadians(fabricObject.angle));

  // Draw the rectangle with sharp corners
  ctx.fillStyle = "rgba(255,255,255, 1)";
  ctx.beginPath();
  ctx.rect(-width / 2, -height / 2, width, height);
  ctx.fill();

  // Draw a single rounded line, centered horizontally within the rectangle
  const lineWidth = 2.5;
  const lineHeight = 16;
  const lineRadius = lineWidth / 2;
  ctx.fillStyle = "#333"; // Line color

  // Draw the rounded line using rounded rectangle
  ctx.beginPath();
  ctx.roundRect(
    -lineWidth / 2,
    -lineHeight / 2,
    lineWidth,
    lineHeight,
    lineRadius
  );
  ctx.fill();

  ctx.restore();
}
