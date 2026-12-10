import javax.microedition.midlet.*;
import javax.microedition.lcdui.*;
import javax.microedition.m3g.*;
import javax.microedition.media.*;

public class Cube3DMIDlet extends MIDlet {
    private Cube3DCanvas canvas;

    protected void startApp() {
        canvas = new Cube3DCanvas();
        Display.getDisplay(this).setCurrent(canvas);
        canvas.start();
    }

    protected void pauseApp() {}

    protected void destroyApp(boolean unconditional) {
        if (canvas != null) canvas.stop();
    }
}

class Cube3DCanvas extends Canvas implements Runnable {
    private World world;
    private Mesh cube;
    private boolean running = false;
    private float angleY = 25.0f;
    private float angleX = 20.0f;
    private float speedY = 3.0f;
    private int noteIdx = 0;
    private static final int[] NOTES = { 60, 64, 67, 72, 67, 64 };

    public Cube3DCanvas() {
        setFullScreenMode(true);
        buildScene();
    }

    private void buildScene() {
        world = new World();
        Background bg = new Background();
        bg.setColor(0x0B1120);
        world.setBackground(bg);

        Camera cam = new Camera();
        float aspect = (float) getWidth() / (float) getHeight();
        cam.setPerspective(55.0f, aspect, 0.5f, 100.0f);
        cam.setTranslation(0.0f, 0.0f, 4.5f);
        world.addChild(cam);
        world.setActiveCamera(cam);

        Light dirLight = new Light();
        dirLight.setMode(Light.DIRECTIONAL);
        dirLight.setColor(0xFFFFFF);
        dirLight.setIntensity(1.1f);
        dirLight.setOrientation(35.0f, 1.0f, 1.0f, 0.0f);
        world.addChild(dirLight);

        Light amb = new Light();
        amb.setMode(Light.AMBIENT);
        amb.setColor(0x556688);
        amb.setIntensity(0.7f);
        world.addChild(amb);

        // 24 vertices (4 per face of cube) with distinct face colors & normals
        short[] pos = {
            // Front (+Z)
            -1, -1,  1,   1, -1,  1,  -1,  1,  1,   1,  1,  1,
            // Back (-Z)
             1, -1, -1,  -1, -1, -1,   1,  1, -1,  -1,  1, -1,
            // Right (+X)
             1, -1,  1,   1, -1, -1,   1,  1,  1,   1,  1, -1,
            // Left (-X)
            -1, -1, -1,  -1, -1,  1,  -1,  1, -1,  -1,  1,  1,
            // Top (+Y)
            -1,  1,  1,   1,  1,  1,  -1,  1, -1,   1,  1, -1,
            // Bottom (-Y)
            -1, -1, -1,   1, -1, -1,  -1, -1,  1,   1, -1,  1
        };

        byte[] norms = {
             0,  0,  127,   0,  0,  127,   0,  0,  127,   0,  0,  127,
             0,  0, -127,   0,  0, -127,   0,  0, -127,   0,  0, -127,
             127, 0,  0,    127, 0,  0,    127, 0,  0,    127, 0,  0,
            -127, 0,  0,   -127, 0,  0,   -127, 0,  0,   -127, 0,  0,
             0,  127, 0,    0,  127, 0,    0,  127, 0,    0,  127, 0,
             0, -127, 0,    0, -127, 0,    0, -127, 0,    0, -127, 0
        };

        // Unsigned RGB bytes (stored in signed Java byte array, cast via unsigned in M3G or 0..127 -> wait!)
        // Use 0..127 safe values OR shorts via VertexArray? Let's use clean vibrant colors in 0..127?
        // Actually our M3G VertexArray reads signed bytes, so let's make sure VertexArray treats color bytes as unsigned (0..255)!
        byte[] cols = {
            // Front: Sky Blue
            (byte) 56, (byte) 189, (byte) 248,
            (byte) 56, (byte) 189, (byte) 248,
            (byte) 56, (byte) 189, (byte) 248,
            (byte) 56, (byte) 189, (byte) 248,
            // Back: Emerald Green
            (byte) 34, (byte) 197, (byte) 94,
            (byte) 34, (byte) 197, (byte) 94,
            (byte) 34, (byte) 197, (byte) 94,
            (byte) 34, (byte) 197, (byte) 94,
            // Right: Coral Red
            (byte) 239, (byte) 68, (byte) 68,
            (byte) 239, (byte) 68, (byte) 68,
            (byte) 239, (byte) 68, (byte) 68,
            (byte) 239, (byte) 68, (byte) 68,
            // Left: Amber Gold
            (byte) 250, (byte) 204, (byte) 21,
            (byte) 250, (byte) 204, (byte) 21,
            (byte) 250, (byte) 204, (byte) 21,
            (byte) 250, (byte) 204, (byte) 21,
            // Top: Violet
            (byte) 168, (byte) 85, (byte) 247,
            (byte) 168, (byte) 85, (byte) 247,
            (byte) 168, (byte) 85, (byte) 247,
            (byte) 168, (byte) 85, (byte) 247,
            // Bottom: Rose
            (byte) 244, (byte) 114, (byte) 182,
            (byte) 244, (byte) 114, (byte) 182,
            (byte) 244, (byte) 114, (byte) 182,
            (byte) 244, (byte) 114, (byte) 182
        };

        VertexArray posArr = new VertexArray(24, 3, 2);
        posArr.set(0, 24, pos);
        VertexArray normArr = new VertexArray(24, 3, 1);
        normArr.set(0, 24, norms);
        VertexArray colArr = new VertexArray(24, 3, 1);
        colArr.set(0, 24, cols);

        VertexBuffer vb = new VertexBuffer();
        vb.setPositions(posArr, 1.0f, null);
        vb.setNormals(normArr);
        vb.setColors(colArr);

        int[] stripLengths = { 4, 4, 4, 4, 4, 4 };
        TriangleStripArray tsa = new TriangleStripArray(0, stripLengths);

        Material mat = new Material();
        mat.setVertexColorTrackingEnable(true);
        PolygonMode pm = new PolygonMode();
        pm.setCulling(PolygonMode.CULL_BACK);
        Appearance app = new Appearance();
        app.setMaterial(mat);
        app.setPolygonMode(pm);

        cube = new Mesh(vb, tsa, app);
        world.addChild(cube);
        System.out.println("M3G_READY");
    }

    public void start() {
        running = true;
        new Thread(this).start();
    }

    public void stop() {
        running = false;
    }

    public void run() {
        while (running) {
            angleY += speedY;
            angleX += 1.2f;
            cube.setOrientation(angleY, 0.0f, 1.0f, 0.0f);
            cube.postRotate(angleX, 1.0f, 0.0f, 0.0f);
            repaint();
            serviceRepaints();
            try {
                Thread.sleep(33);
            } catch (InterruptedException e) {
                break;
            }
        }
    }

    protected void keyPressed(int keyCode) {
        int a = getGameAction(keyCode);
        if (a == LEFT) speedY -= 2.0f;
        else if (a == RIGHT) speedY += 2.0f;
        else if (a == UP) angleX -= 15.0f;
        else if (a == DOWN) angleX += 15.0f;
        else if (a == FIRE || keyCode == KEY_NUM5) {
            try {
                Manager.playTone(NOTES[noteIdx % NOTES.length], 140, 80);
                noteIdx++;
                System.out.println("TONE:" + noteIdx);
            } catch (Exception e) {}
        }
    }

    protected void paint(Graphics g) {
        Graphics3D g3d = Graphics3D.getInstance();
        g3d.bindTarget(g);
        g3d.render(world);
        g3d.releaseTarget();

        g.setColor(0xFFFFFF);
        g.drawString("JSR-184 M3G 3D", getWidth() / 2, 10, Graphics.HCENTER | Graphics.TOP);
        g.setColor(0x94A3B8);
        g.drawString("Arrows:Spin  OK:Tone", getWidth() / 2, getHeight() - 18, Graphics.HCENTER | Graphics.TOP);
    }
}
