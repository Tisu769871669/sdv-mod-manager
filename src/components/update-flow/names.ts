/** 下载器给文件名加的 32 位哈希前缀（例如 9f2c…5f60-Name.zip）不给玩家看 */
export function cleanFilename(name: string): string {
  return name.replace(/^[0-9a-f]{32}-/i, "");
}
