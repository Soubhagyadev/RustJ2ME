package javax.microedition.lcdui;

public abstract class Displayable {
    public String getTitle() { return null; }
    public void setTitle(String s) {}
    public void addCommand(Command cmd) {}
    public void removeCommand(Command cmd) {}
    public void setCommandListener(CommandListener l) {}
    public int getWidth() { return 240; }
    public int getHeight() { return 320; }
    public boolean isShown() { return true; }
}
