# FAQ and troubleshooting

## Why are the nine sample hosts missing?

For the development server, run `pnpm --dir client fixture` to enable sample data. Normal builds do not fall back to examples on connection failure. Reopen the local address from the [quick start](./start.md).

## Why does search return nothing?

Search runs inside the current group. Select **全部连接** (All connections), press **Ctrl + K** and enter `nginx`. If the host appears, check the previous group, tags or favorite status.

## Why is there only one terminal for this host?

Reopening a host reuses the first tab. Select **+** beside the tabs to add one. To close the final tab, use **断开连接** (Disconnect).

## Where did the tree or AI panel go?

In narrow windows, select **文件** (Files) in the center and navigate the list. Use **AI 助手** (AI assistant) in the title bar to toggle the panel. After widening the window, double-click a divider to restore its default width.

## Why is a saved file missing?

Save updates memory only. The queue demonstrates actions. No file is written to disk. Keep a separate copy of any non-sensitive text you need before reloading.

## The page will not open, or preferences are lost

Check that the development process is running. If the port is occupied, identify the other process before taking action. Check that session storage is enabled and remove large backgrounds. For a report, include OS version, Edge version, zoom and reproduction steps. Follow the [privacy guide](./privacy.md).
