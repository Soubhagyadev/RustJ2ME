import javax.microedition.midlet.*;
import javax.microedition.lcdui.*;
import javax.microedition.lcdui.game.*;

public class GameApiMIDlet extends MIDlet {
    private DemoGameCanvas canvas;

    protected void startApp() {
        canvas = new DemoGameCanvas();
        Display.getDisplay(this).setCurrent(canvas);
        canvas.start();
    }

    protected void pauseApp() {}

    protected void destroyApp(boolean unconditional) {
        if (canvas != null) canvas.stop();
    }
}

class DemoGameCanvas extends GameCanvas implements Runnable {
    private boolean running = false;
    private LayerManager lm;
    private Sprite player;
    private Sprite target;
    private TiledLayer tiles;
    private int hits = 0;

    public DemoGameCanvas() {
        super(true);
        // Build a 16x16 sprite sheet with 2 frames using RGB arrays
        int[] heroRgb = new int[32 * 16];
        for (int y = 0; y < 16; y++) {
            for (int x = 0; x < 16; x++) {
                heroRgb[y * 32 + x] = 0xFF38BDF8;       // Frame 0: cyan
                heroRgb[y * 32 + 16 + x] = 0xFFFACC15;  // Frame 1: gold
            }
        }
        Image heroImg = Image.createRGBImage(heroRgb, 32, 16, true);
        player = new Sprite(heroImg, 16, 16);
        player.setPosition(20, 40);

        int[] boxRgb = new int[16 * 16];
        for (int i = 0; i < boxRgb.length; i++) boxRgb[i] = 0xFFEF4444;
        Image boxImg = Image.createRGBImage(boxRgb, 16, 16, true);
        target = new Sprite(boxImg);
        target.setPosition(60, 40);

        int[] tileRgb = new int[16 * 16];
        for (int i = 0; i < tileRgb.length; i++) tileRgb[i] = 0xFF1E293B;
        Image tileImg = Image.createRGBImage(tileRgb, 16, 16, true);
        tiles = new TiledLayer(15, 20, tileImg, 16, 16);
        for (int r = 0; r < 20; r++) {
            for (int c = 0; c < 15; c++) {
                if ((r + c) % 2 == 0) tiles.setCell(c, r, 1);
            }
        }

        lm = new LayerManager();
        lm.append(player);
        lm.append(target);
        lm.append(tiles);
    }

    public void start() {
        running = true;
        new Thread(this).start();
    }

    public void stop() {
        running = false;
    }

    public void run() {
        Graphics g = getGraphics();
        int tick = 0;
        while (running) {
            int ks = getKeyStates();
            if ((ks & LEFT_PRESSED) != 0) {
                player.move(-4, 0);
                player.setTransform(Sprite.TRANS_MIRROR);
            }
            if ((ks & RIGHT_PRESSED) != 0) {
                player.move(4, 0);
                player.setTransform(Sprite.TRANS_NONE);
            }
            if ((ks & UP_PRESSED) != 0) player.move(0, -4);
            if ((ks & DOWN_PRESSED) != 0) player.move(0, 4);

            if (tick % 10 == 0) {
                player.nextFrame();
            }
            if (player.collidesWith(target, false)) {
                hits++;
                System.out.println("COLLISION:" + hits);
                target.setPosition((target.getX() + 48) % 180 + 20, (target.getY() + 36) % 220 + 20);
            }

            g.setColor(0x0F172A);
            g.fillRect(0, 0, getWidth(), getHeight());
            lm.paint(g, 0, 0);
            g.setColor(0xFFFFFF);
            g.drawString("MIDP2 GAME API", 10, 8, Graphics.LEFT | Graphics.TOP);
            g.drawString("HITS:" + hits, 10, 22, Graphics.LEFT | Graphics.TOP);
            flushGraphics();

            tick++;
            try {
                Thread.sleep(33);
            } catch (InterruptedException e) {
                break;
            }
        }
    }
}
