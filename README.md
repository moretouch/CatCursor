# 猫猫光标 · Windows / macOS 原生 Rust 版

**Windows 10/11 x64**：双击 `CatCursor.exe`，在通知区域找到猫咪图标。首次运行前请先退出参考版。EXE 已嵌入图标和动作数据，不需要 WebView2、Node.js 或 .NET。

**macOS 14+（Apple Silicon / Intel）**：解压 `CatCursor-macOS-universal.zip`，将「猫猫光标.app」拖入应用程序目录，启动后点击菜单栏猫咪图标。应用不显示 Dock 图标。macOS 宿主使用 AppKit，不加载 WebKit；动作、渲染与毛线球逻辑同 Windows 版共享。

## 操作

- 红点中心是点击位置。移动鼠标时小猫跟随、转身、走路或奔跑；静止后坐下、趴下、入睡，再移动唤醒。
- 左键、右键、中键分别触发左爪、右爪和双爪。左键按住并移动至少 3 个单位（Windows 物理像素，macOS 点）开始拖动选区；拖动时显示系统光标，小猫和毛线球逐渐变透明，小猫会稍微离开光标，减少遮挡文字，松开后毛线球继续滚动、反弹并淡出。
- 滚轮控制翻滚方向；轻缓往复移动触发爱心和呼噜，快速大幅往复移动触发转圈、摔倒和星星。
- 右击 Windows 托盘或点击 macOS 菜单栏图标，可切换黑猫、橘猫、三花猫、布偶猫、狸花猫、暹罗猫、阿比西尼亚猫和小蓝咪。菜单还提供小/中/大、动作预览、暂停或退出。预览期间保持鼠标静止，移动即可返回跟随。加载、伸懒腰、喵叫等也可在预览中查看；喵叫是视觉效果，不播放声音。
- 勾选「按键气泡」后，气泡显示单键及组合键（`CTRL+SHIFT+S`、`CMD+C` 等）。间隔不超过 0.55 秒的连续输入合并为最近最多 5 次按键，如 `... S H U R U`；按住 Shift 连按显示 `SHIFT+(... A D)`。长键名会减少可见条数。松开后约 1.2 秒消失。按美式键位标注，不显示输入法转换结果。macOS 可能需要在「隐私与安全性」中允许「输入监控」和「辅助功能」，然后重新打开应用并勾选。
- 开启气泡时，系统报告密码框获得焦点后，猫咪会背向输入位置，距离过近时走远。气泡改为独立循环的问号动画，不反映密码长度。无法确认焦点时不显示按键。自绘控件、远程桌面等可能未正确标记密码框，**输入敏感信息前仍建议关闭按键气泡**。
- 按键气泡首次启动默认关闭，之后会记住上次的开关状态。macOS 权限不足时不会自动开启。启用且未暂停时，短暂在内存中处理按键状态，气泡关闭后清空序列，不写盘、不上传。仅查询控件属性和位置，不读取输入框内容。
- 悬停查看近期帧率和最长帧间隔。Windows 还支持双击托盘暂停或恢复。macOS 设置通过 `NSUserDefaults` 保存；Windows 设置保存在 `%LOCALAPPDATA%\CatCursor\preferences.txt`，与参考版共用。鼠标事件只在本机内存中处理。
- 拖动文本时，猫咪会增加一定透明，减少遮挡文字。丢出毛球，小猫会跟随毛球继续奔跑。

**Windows**：程序会临时将当前会话中的常用系统指针替换为红点指针，不写入系统指针方案。暂停或退出时重新加载原方案。第二个 CatCursor 进程用于主进程意外退出时恢复指针。如果两个进程都被强制结束，请在 EXE 所在目录执行 `./CatCursor.exe --restore`，或在 `main.cpl` 的指针选项卡重新应用原方案。自绘指针、独占全屏或安全桌面的表现可能不同。

**macOS**：暂停或退出时恢复系统指针。和参考版相同，后台隐藏指针依赖可选的非公开系统接口；如不可用，菜单会提示保留原指针，红点和系统指针可能同时显示。打包脚本仅进行临时签名，未进行 Developer ID 签名或 Apple 公证。

## 更新与开机启动

- 右击 Windows 托盘图标或点击 macOS 菜单栏图标，勾选「开机启动」后，下次登录时自动运行。默认关闭，再次点击即可取消。macOS 可能要求在系统设置中批准登录项。Windows 便携版移动位置后请重新勾选。
- 启动时及每 24 小时在后台向 GitHub 查询 moretouch/CatCursor 的最新正式版，检查失败后 1 小时重试。打开菜单可查看结果或手动检查。发现新版本后，点击「一键升级到 … 并重启」才会下载；程序会校验 GitHub 发布资产的 SHA-256，再原位替换并重启，保留设置。请确保程序目录可写，macOS 请先将应用移出压缩包并放入应用程序目录。
- 检查更新使用系统 curl，不发送按键或鼠标数据。发布时请使用如 `v0.2.2` 的语义化版本标签，自动发布构建使用标签作为当前版本，本地构建默认使用 Cargo.toml 版本。

## 自动发布

- 推送 `v*` 标签会自动创建 GitHub Release。Windows 和 macOS 分别构建并上传；某一平台失败不会阻止另一平台发布成功的文件。
- Windows 提供便携 EXE、ZIP 和安装程序（文件名以 `-Setup.exe` 结尾）；macOS 提供 Universal ZIP 与 SHA-256 校验文件。

## macOS 远程构建

- GitHub Actions：在默认分支手动运行 **macOS Universal (manual)** 可单独构建并下载工作流产物。
- 其他 CI 可在 Xcode 15+ 与 Rust stable 环境运行以下命令：

```bash
export MACOSX_DEPLOYMENT_TARGET=14.0
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo test --locked --release
bash macos/package.sh
```

保存 `dist/CatCursor-macOS-universal.zip` 及同名 `.sha256` 文件。

## Windows 构建与验证

安装 Rust MSVC 工具链、Visual Studio C++ 生成工具和 Windows SDK，在源码根目录执行：

```powershell
cargo build --locked --release
cargo test --locked --release
cargo clippy --all-targets -- -D warnings
(Start-Process .\target\release\CatCursor.exe -ArgumentList '--self-test' -WindowStyle Hidden -Wait -PassThru).ExitCode
```

`cargo test` 会输出 `target/poses.png`。`--self-test` 启动恢复进程，创建并销毁测试指针，检查隐藏图层、鼠标穿透、动作和模拟拖放，不安装系统指针。退出码 0 表示成功，日志在 `%LOCALAPPDATA%\CatCursor\test.log`。

## 实现与素材来源

- `src/macos.rs`、`macos/AppKit.m`：Rust 场景与原生 AppKit 桥接层，使用独立的猫、毛线球和红点透明面板。
- `src/windows.rs`、`src/native.rs`：原生 Win32 消息循环、系统托盘、鼠标钩子、DPI、透明分层窗口及恢复进程。目标更新率 60 Hz，Windows 小猫睡着时降至 24 FPS。macOS 目前固定为 60 FPS。实际帧率取决于硬件、缩放和负载。
- `src/cat.rs`、`src/yarn.rs`：动作切换和混合、往复手势识别、拍击落点、毛线球旋转、惯性、边缘碰撞和线尾约束。
- `src/rig.rs`、`src/render.rs`：运行时插值、三维旋转、22° 正交投影、深度遮挡、贴纸描边、毛色、表情、阴影与粒子。CPU 超采样后直接写入预乘 BGRA 位图。渲染器和行为控制器是重写实现，描边、动作衔接和部分特效与原版存在差异。
- `assets/AppIcon.ico` 和 `assets/AppIcon.png` 来自 `SpaceX-Vision/CatCursor`。`assets/rig.bin` 是从所提供的 MIT 版 `Resources/cat.js` 离线提取的模型数据，不是脚本或视频。取 `CatClips` 的 16 段动作和 `stretchAt(t, 17 × 1.45)` 拖拽姿态，按 `ceil(时长 × 60)` 等分并保留两端点，记录相机投影前经地面压缩的椭球。片段顺序及偏移见 `rig.rs`。共 2167 帧，每帧 579 个小端 f32：61 组 `(x,y,z,xx,xy,xz,yy,yz,zz)`，头部三轴 9 个分量，眼睛 6、嘴巴 1、加载指示 2、阴影 2、特效 10。构建和运行不读取 `CatCursor-main`。

