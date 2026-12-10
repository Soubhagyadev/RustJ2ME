package javax.microedition.lcdui;

import javax.microedition.midlet.MIDlet;

public class Display {
    public static Display getDisplay(MIDlet m) { return null; }
    public void setCurrent(Displayable next) {}
    public void setCurrent(Alert alert, Displayable next) {}
    public Displayable getCurrent() { return null; }
    public boolean isColor() { return true; }
    public int numColors() { return 16777216; }
    public void callSerially(Runnable r) {}
}
