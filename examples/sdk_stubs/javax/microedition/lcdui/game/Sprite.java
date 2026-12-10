package javax.microedition.lcdui.game;

import javax.microedition.lcdui.Graphics;
import javax.microedition.lcdui.Image;

public class Sprite extends Layer {
    public static final int TRANS_NONE = 0;
    public static final int TRANS_MIRROR_ROT180 = 1;
    public static final int TRANS_MIRROR = 2;
    public static final int TRANS_ROT180 = 3;
    public static final int TRANS_MIRROR_ROT270 = 4;
    public static final int TRANS_ROT90 = 5;
    public static final int TRANS_ROT270 = 6;
    public static final int TRANS_MIRROR_ROT90 = 7;

    public Sprite(Image image) {}
    public Sprite(Image image, int frameWidth, int frameHeight) {}
    public void setFrame(int sequenceIndex) {}
    public final int getFrame() { return 0; }
    public void nextFrame() {}
    public void prevFrame() {}
    public void setTransform(int transform) {}
    public void defineCollisionRectangle(int x, int y, int width, int height) {}
    public final boolean collidesWith(Sprite s, boolean pixelLevel) { return false; }
    public final boolean collidesWith(TiledLayer t, boolean pixelLevel) { return false; }
    public void paint(Graphics g) {}
}
