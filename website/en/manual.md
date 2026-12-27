# Workbench guide

This guide covers both the offline sample and the desktop development build. The [quick start](./start.md) uses sample data in the preview window. On a live connection, saving, uploading and deleting can permanently change remote data. Use an authorized, isolated directory.

## Terminal tabs and hosts

Select **+** beside the current terminal tab. The new name ends in **· 2**, while the directory still shows one active host. Return to the directory, open another host and use the tabs to switch back. Check the active label and user before acting.

Closing the active tab selects the neighbor on the right, or the left if there is no right neighbor. **断开连接** (Disconnect) in the top bar acts on the active host. In directory details it acts on the selected host.

- In the offline sample, you can only search and copy output. You cannot close the last tab directly. Disconnect removes all tabs for that host.
- In the desktop development build, input goes to the host in the active tab. You cannot close the last live terminal directly. Disconnect ends all live terminals for that host and keeps their output read-only. Check the selected tab before typing again.

## Terminal input and search

The desktop development build sends keystrokes directly to the remote host. After **Ctrl + K** takes you to the directory, check the host and tab number when you return. Click inside the terminal before typing. When using an input method, select the candidate and check the echoed text before pressing **Enter**. If nothing appears, check whether the remote program hides input before you type it again.

Press **Ctrl + F** to search the current terminal’s output. In the search box, **Enter** moves to the next match and **Shift + Enter** to the previous one. Press **Esc** to close search. Keystrokes then go to the live terminal again.

In the desktop development build, open **更多操作** (More actions) on the terminal tab bar and choose **复制终端内容** (Copy terminal contents). **已复制终端内容** confirms that the system clipboard now holds the text of the active terminal buffer, including retained scrollback. Even if you select one line, this menu action copies the entire buffer. [Check for sensitive output](./privacy.md#terminal-clipboard) before sharing.

To paste into a live terminal, review the full line locally and check the destination host. Click inside the terminal and press **Ctrl + V**. The text goes directly to the remote program. The client blocks pasted text containing line breaks or control characters. If the text is too long, review it in smaller sections and check the target and order before entering each one.

## Reconnect in the desktop development build

These steps require a desktop session on an authorized test host. If the connection drops or the remote shell exits, the original terminal keeps its output read-only. The host bar shows the exit code when available.

- Select **重新连接** (Reconnect), check the host and sign-in method, and confirm login. Single-hop connections still verify both hosts. After cancelling, return to the workbench from the directory to review earlier output.
- A successful login opens a fresh terminal. The client does not replay unconfirmed input or restore the original process. Check the remote result before retrying any action.
- Choose **切回在线终端** (Switch to live terminal) if another terminal for that host is online. Review the profile in the directory if the address, port, account, sign-in method or jump host changed.

## Remote files in the desktop development build

Use an authorized, isolated test host and a dedicated folder. Sign in and choose **文件** (Files). The server must offer SFTP v3 and determines the initial directory. An arrow expands a folder. Its name opens it. Listings are limited to 4096 entries. Links and special files cannot be opened as regular files.

1. Choose **新建文件** (New file) and enter `notes.txt`. Use **更多** (More) for a new directory. Right-click an entry to rename or permanently delete it. Directories must be empty.
2. Edit UTF-8 text up to 512 KiB and press Ctrl+S. Saving stages a sibling file, rechecks the original, replaces it and reads the result back. The server must support `posix-rename@openssh.com` and permit the operation. Edits made during a save remain unsaved.
3. On conflict, open **草稿** (Drafts). Compare the original, remote content and local edits. Copy what you need before discarding a draft. Reload, verify the destination and merge manually. SFTP v3 cannot guarantee an atomic version check across writers. Replacement may affect hard links, extended attributes and ACLs. Back up important files first.
4. Check the remote file after permission, encoding or acknowledgement errors. Reconnect to the same account and route to recover drafts in this process. Drafts expire on exit.

## Transfers and monitoring in the desktop development build

Choose **上传** (Upload) in a directory or right-click a regular file and choose **下载** (Download). Pick a local source or a new destination in the system dialog. Existing targets are protected. Open **传输队列** (Transfers) in the workbench title bar to check byte counts. Read-back verification uses extra bandwidth.

To use one folder in the current window, open **主题** (Theme) → **下载目录** (Download directory) → **更改目录** (Change folder). Choose a writable local folder. The app displays only its name. Enter a new filename for each download in the system dialog. Saving outside the chosen folder is blocked. Cancelling the picker keeps the previous setting. Select the folder again if it moves or gets replaced. Changes apply to new jobs only. Choose **恢复默认目录** (Restore default), reload or quit to pick a location for each download again.

- Paused or disconnected transfers keep local file handles open. Sign in on the same route and choose **继续传输** (Resume). The client checks identity, version, offset and the existing bytes. If content has changed, verify the source and start a new job. Resume works only in the current process.
- Cancel uploads while connected to the original host so the client can clean up. If reconnection is impossible, explicitly abandon a paused upload to release the local file. Abandoning, forced exit or lost acknowledgements may leave remote `.mistport-*.part` or `.mistport-*.tmp` files. Verify the path, ownership and contents before taking further action.
- Open **监控** (Monitor) on Linux. CPU and network rates need two samples. Storage covers the root filesystem. Traffic covers non-loopback interfaces. Process CPU shows the lifetime average. Missing GPUs, restricted commands and failed readings show as unavailable.

## Closing the desktop development build

If you have unsaved drafts or unfinished transfers, closing the window opens **退出雾港 SSH？** (Quit Mistport SSH?). Check each warning before choosing an action.

- **返回处理** (Go back) keeps your drafts and terminal sessions open. Active downloads continue. Save your edits in **文件** (Files) and check the result. Then finish or cancel pending jobs in **传输队列** (Transfers). If a remote file operation is still unconfirmed, wait for the write and read-back to finish.
- **放弃并退出** (Discard and quit) discards drafts, disconnects terminals and stops transfers. You must reconnect after restarting, and you cannot resume those transfers. Quitting stops the client from waiting for a model reply. It cannot recall a message already sent to the model.

## Navigate and edit offline sample files

- Use the arrow to expand a folder. Click its name to open **文件** (Files). Breadcrumbs and the parent button take you back. In narrow windows, use the central list when the tree is hidden.
- Open `/var/www/app/server.js` and add a sample comment. Switch views and return. Your unsaved edit remains. **Tab** inserts two spaces. **Ctrl + S** updates the in-memory copy.
- Make another change, then choose **撤销修改** (Revert) to restore the last saved version. Tabs of one host share drafts. Other hosts keep separate copies. Reloading discards edits.

<SampleScreen scene="editor" />

No SFTP connection exists. Saving cannot verify remote permissions, concurrent writes or disk state. Do not use these files as backups.

## Queue and monitoring

Right-click a sample file and choose **下载** (Download). The badge includes waiting and paused jobs. Pause, resume or remove a job. Close and reopen the panel to see remaining jobs. **下载目录** (Download directory) in settings displays a selection only. Progress does not indicate a real transfer.

Select **监控** (Monitor) for sample CPU, GPU, memory, disk, network and process readings. Check the title when switching hosts. Fixed values cannot diagnose a real incident.

## AI conversations and models

1. In **当前会话** (Current conversation) choose the second entry to see the Docker example. Switching clears the composer. Keep a copy of any draft you need.
2. **新增会话** (New conversation) adds a conversation at the top. Deleting selects a neighbor. The last conversation cannot be deleted.
3. Use the model button below the input to select a local or API example. The badge changes with it. Choose **管理模型…** (Manage models), filter the list and add `local-demo`. Reopen the chooser to see it.

Switching models keeps your conversation and sends nothing. Models and credential indicators are examples. Send, insert and execute report that no action was taken. See [data boundaries](./privacy.md).

## Model requests in the desktop development build

1. Sign in to an isolated test host. Open **AI 助手 → 模型管理 → 添加模型**. Enter the name of an installed Ollama chat model or select **API 提供商** and enter an OpenAI-compatible HTTPS base URL and model name. The client appends `/chat/completions` when needed. Verify who operates the endpoint. Enter keys only in the Windows credential dialog after approval.
2. Ask “Explain file permissions” and select Send. Only this message is included by default. **关联当前终端** adds just the terminal label and username. Review the destination, model and exact body before **授权并发送**. Cancel to restore the draft. The preview expires after two minutes.
3. To rotate an API key, select **本次重新输入** and keep the username `API-Key`. Saving requires both your opt-in in the system dialog and a successful request. Cancellation or storage failure can leave the old key in place.
4. Insert a complete single-line shell block into the original terminal’s draft. Check the prompt, pending input, host and privileges. Select **核对执行** or **执行** to review the full command. Only **确认发送并回车** sends it with Enter. Multiline blocks and unsafe control characters have no execution action.

Each request accepts up to 16 KiB including context. Start a new conversation after 32 turns. Models and chats last only for the current window. Cancellation and the 90-second timeout stop waiting. Check for processing or charges before retrying.
