# Workbench guide

Open a sample host using the [quick start](./start.md). These actions affect the current preview window only. Terminal output, files and metrics are examples.

## Terminal tabs and hosts

Select **+** beside the current terminal tab. The new name ends in **· 2**, while the directory still shows one active host. Return to the directory, open another host and use the tabs to switch back. Check the active label and user before acting.

Closing the active tab selects the neighbor on the right, or the left if there is no right neighbor. You cannot close the last tab directly. **断开连接** (Disconnect) ends all tabs of the active host. In directory details it acts on the selected host. You can search and copy output, but cannot run remote commands.

## Reconnect in the desktop development build

These steps require a desktop session on an authorized test host. If the connection drops or the remote shell exits, the original terminal keeps its output read-only. The host bar shows the exit code when available.

- Select **重新连接** (Reconnect), check the host and sign-in method, and confirm login. Single-hop connections still verify both hosts. After cancelling, return to the workbench from the directory to review earlier output.
- A successful login opens a fresh terminal. The client does not replay unconfirmed input or restore the original process. Check the remote result before retrying any action.
- Choose **切回在线终端** (Switch to live terminal) if another terminal for that host is online. Review the profile in the directory if the address, port, account, sign-in method or jump host changed.

## Navigate and edit files

- Use the arrow to expand a folder. Click its name to open **文件** (Files). Breadcrumbs and the parent button take you back. In narrow windows, use the central list when the tree is hidden.
- Open `/var/www/app/server.js` and add a sample comment. Switch views and return. Your unsaved edit remains. **Tab** inserts two spaces. **Ctrl + S** updates the in-memory copy.
- Make another change, then choose **撤销修改** (Revert) to restore the last saved version. Tabs of one host share drafts. Other hosts keep separate copies. Reloading discards edits.

No SFTP connection exists. Saving cannot verify remote permissions, concurrent writes or disk state. Do not use these files as backups.

## Queue and monitoring

Right-click a sample file and choose **下载** (Download). The badge includes waiting and paused jobs. Pause, resume or remove a job. Close and reopen the panel to see remaining jobs. **下载目录** (Download directory) in settings displays a selection only. Progress does not indicate a real transfer.

Select **监控** (Monitor) for sample CPU, GPU, memory, disk, network and process readings. Check the title when switching hosts. Fixed values cannot diagnose a real incident.

## AI conversations and models

1. In **当前会话** (Current conversation) choose the second entry to see the Docker example. Switching clears the composer. Keep a copy of any draft you need.
2. **新增会话** (New conversation) adds a conversation at the top. Deleting selects a neighbor. The last conversation cannot be deleted.
3. Use the model button below the input to select a local or API example. The badge changes with it. Choose **管理模型…** (Manage models), filter the list and add `local-demo`. Reopen the chooser to see it.

Switching models keeps your conversation and sends nothing. Models and credential indicators are examples. Send, insert and execute report that no action was taken. See [data boundaries](./privacy.md).
