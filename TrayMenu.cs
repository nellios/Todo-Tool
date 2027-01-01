using Forms = System.Windows.Forms;

namespace Todo;

internal sealed class TrayMenu : Forms.ContextMenuStrip
{
    internal TrayMenu(Action show, Action hide, Action create, Action settings, Action quit)
    {
        Items.Add("显示全部", null, (_, _) => show());
        Items.Add("隐藏全部", null, (_, _) => hide());
        Items.Add(new Forms.ToolStripSeparator());
        Items.Add("新建卡片", null, (_, _) => create());
        Items.Add("卡片设置", null, (_, _) => settings());
        Items.Add(new Forms.ToolStripSeparator());
        Items.Add("退出", null, (_, _) => quit());
    }
}
