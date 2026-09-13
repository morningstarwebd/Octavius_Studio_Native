export const download = (url: string, filename: string) => {
  try {
    const link = document.createElement("a");
    link.href = url;
    link.download = filename;
    link.style.display = "none";
    document.body.appendChild(link);
    link.click();
    requestAnimationFrame(() => {
      document.body.removeChild(link);
    });
  } catch (error) {
    console.error(
      "Download error:",
      error instanceof Error ? error.message : String(error),
    );
  }
};
