# 猫猫光标 · Windows 原生 Rust 版

面向 Windows 10/11 x64。双击 `CatCursor.exe`，在通知区域找到猫咪图标。首次运行前请先退出参考版。EXE 已嵌入图标和动作数据，不需要 WebView2、Node.js 或 .NET。

## 操作

- 红点中心是点击位置。移动鼠标时小猫跟随、转身、走路或奔跑；静止后坐下、趴下、入睡，再移动唤醒。
- 左键、右键、中键分别触发左爪、右爪和双爪。左键按住并移动至少 3 个物理像素开始拖动，红点暂时隐藏，松开后毛线球继续滚动、反弹并淡出。
- 滚轮控制翻滚方向；轻缓往复移动触发爱心和呼噜，快速大幅往复移动触发转圈、摔倒和星星。
- 右击托盘选择黑猫或橘猫、小/中/大、动作预览、暂停或退出。预览期间保持鼠标静止，移动即可返回跟随。加载、伸懒腰、喵叫等也可在预览中查看；喵叫是视觉效果，不播放声音。
- 双击托盘暂停或恢复，悬停查看近期帧率和最长帧间隔。设置保存在 `%LOCALAPPDATA%\CatCursor\preferences.txt`，与参考版共用。鼠标事件只在本机内存中处理。

程序会临时替换当前会话中的常用系统指针，不写入系统指针方案。暂停或退出时重新加载原方案。第二个 CatCursor 进程用于主进程意外退出时恢复指针。如果两个进程都被强制结束，请在 EXE 所在目录执行 `./CatCursor.exe --restore`，或在 `main.cpl` 的指针选项卡重新应用原方案。自绘指针、独占全屏或安全桌面的表现可能不同。

## 构建与验证

安装 Rust MSVC 工具链、Visual Studio C++ 生成工具和 Windows SDK，在源码根目录执行：

```powershell
cargo build --locked --release
cargo test --locked --release
cargo clippy --all-targets -- -D warnings
(Start-Process .\target\release\CatCursor.exe -ArgumentList '--self-test' -WindowStyle Hidden -Wait -PassThru).ExitCode
```

`cargo test` 会输出 `target/poses.png`。`--self-test` 启动恢复进程，创建并销毁测试指针，检查隐藏图层、鼠标穿透、动作和模拟拖放，不安装系统指针。退出码 0 表示成功，日志在 `%LOCALAPPDATA%\CatCursor\test.log`。

## 实现与素材来源

- `src/main.rs`、`src/native.rs`：原生 Win32 消息循环、系统托盘、鼠标钩子、DPI、透明分层窗口及恢复进程。目标更新率 120 Hz，实际帧率取决于硬件、缩放和负载。
- `src/cat.rs`、`src/yarn.rs`：动作切换和混合、往复手势识别、拍击落点、毛线球旋转、惯性、边缘碰撞和线尾约束。
- `src/rig.rs`、`src/render.rs`：运行时插值、三维旋转、22° 正交投影、深度遮挡、贴纸描边、毛色、表情、阴影与粒子。CPU 超采样后直接写入预乘 BGRA 位图。渲染器和行为控制器是重写实现，描边、动作衔接和部分特效与原版存在差异。
- `assets/AppIcon.ico` 来自 `CatCursor-main/Assets`。`assets/rig.bin` 是从所提供的 MIT 版 `Resources/cat.js` 离线提取的模型数据，不是脚本或视频。取 `CatClips` 的 16 段动作和 `stretchAt(t, 17 × 1.45)` 拖拽姿态，按 `ceil(时长 × 60)` 等分并保留两端点，记录相机投影前经地面压缩的椭球。片段顺序及偏移见 `rig.rs`。共 2167 帧，每帧 579 个小端 f32：61 组 `(x,y,z,xx,xy,xz,yy,yz,zz)`，头部三轴 9 个分量，眼睛 6、嘴巴 1、加载指示 2、阴影 2、特效 10。构建和运行不读取 `CatCursor-main`。

原作及素材许可见 `LICENSE`。此版本仅实现 Windows 原生宿主，不包含 macOS 宿主。
