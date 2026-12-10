import javax.microedition.midlet.*;
import javax.microedition.lcdui.*;
import javax.microedition.rms.*;
import javax.microedition.media.*;
import java.util.Random;
import java.io.*;

public class SnakeMIDlet extends MIDlet implements CommandListener {
    private Display display;
    private SnakeCanvas canvas;
    private Command cmdRestart;
    private Command cmdExit;

    protected void startApp() {
        display = Display.getDisplay(this);
        canvas = new SnakeCanvas();
        cmdRestart = new Command("Restart", Command.OK, 1);
        cmdExit = new Command("Exit", Command.EXIT, 2);
        canvas.addCommand(cmdRestart);
        canvas.addCommand(cmdExit);
        canvas.setCommandListener(this);
        display.setCurrent(canvas);
        canvas.start();
    }

    protected void pauseApp() {}

    protected void destroyApp(boolean unconditional) {
        if (canvas != null) canvas.stop();
    }

    public void commandAction(Command c, Displayable d) {
        if (c == cmdRestart) {
            canvas.resetGame();
        } else if (c == cmdExit) {
            destroyApp(true);
            notifyDestroyed();
        }
    }
}

class SnakeCanvas extends Canvas implements Runnable {
    private static final int CELL = 12;
    private int cols, rows;
    private int[] sx = new int[512];
    private int[] sy = new int[512];
    private int length;
    private int dirX = 1, dirY = 0;
    private int nextDirX = 1, nextDirY = 0;
    private int foodX, foodY;
    private int score = 0;
    private int highScore = 0;
    private boolean gameOver = false;
    private boolean running = false;
    private Random rand = new Random();

    public SnakeCanvas() {
        cols = getWidth() / CELL;
        rows = (getHeight() - 36) / CELL;
        loadHighScore();
        resetGame();
    }

    public void start() {
        running = true;
        new Thread(this).start();
    }

    public void stop() {
        running = false;
    }

    public void resetGame() {
        length = 4;
        int startX = cols / 2;
        int startY = rows / 2;
        for (int i = 0; i < length; i++) {
            sx[i] = startX - i;
            sy[i] = startY;
        }
        dirX = 1; dirY = 0;
        nextDirX = 1; nextDirY = 0;
        score = 0;
        gameOver = false;
        spawnFood();
        repaint();
    }

    private void spawnFood() {
        for (int tries = 0; tries < 100; tries++) {
            int fx = rand.nextInt(cols);
            int fy = rand.nextInt(rows);
            boolean onSnake = false;
            for (int i = 0; i < length; i++) {
                if (sx[i] == fx && sy[i] == fy) {
                    onSnake = true;
                    break;
                }
            }
            if (!onSnake) {
                foodX = fx;
                foodY = fy;
                return;
            }
        }
        foodX = 1;
        foodY = 1;
    }

    private void loadHighScore() {
        try {
            RecordStore rs = RecordStore.openRecordStore("SnakeHS", true);
            if (rs.getNumRecords() > 0) {
                byte[] b = rs.getRecord(1);
                DataInputStream dis = new DataInputStream(new ByteArrayInputStream(b));
                highScore = dis.readInt();
            }
            rs.closeRecordStore();
        } catch (Exception e) {
            highScore = 0;
        }
    }

    private void saveHighScore() {
        try {
            RecordStore rs = RecordStore.openRecordStore("SnakeHS", true);
            ByteArrayOutputStream baos = new ByteArrayOutputStream();
            DataOutputStream dos = new DataOutputStream(baos);
            dos.writeInt(highScore);
            byte[] data = baos.toByteArray();
            if (rs.getNumRecords() == 0) {
                rs.addRecord(data, 0, data.length);
            } else {
                rs.setRecord(1, data, 0, data.length);
            }
            rs.closeRecordStore();
        } catch (Exception e) {
            // ignore
        }
    }

    public void run() {
        while (running) {
            if (!gameOver) {
                step();
            }
            repaint();
            serviceRepaints();
            try {
                Thread.sleep(110);
            } catch (InterruptedException e) {
                break;
            }
        }
    }

    private void step() {
        dirX = nextDirX;
        dirY = nextDirY;
        int nx = (sx[0] + dirX + cols) % cols;
        int ny = (sy[0] + dirY + rows) % rows;

        for (int i = 0; i < length; i++) {
            if (sx[i] == nx && sy[i] == ny) {
                gameOver = true;
                return;
            }
        }

        boolean ate = (nx == foodX && ny == foodY);
        if (ate && length < sx.length - 1) {
            length++;
            score += 10;
            try { Manager.playTone(76, 70, 75); } catch (Exception e) {}
            if (score > highScore) {
                highScore = score;
                saveHighScore();
            }
            spawnFood();
        }

        for (int i = length - 1; i > 0; i--) {
            sx[i] = sx[i - 1];
            sy[i] = sy[i - 1];
        }
        sx[0] = nx;
        sy[0] = ny;
    }

    protected void keyPressed(int keyCode) {
        int action = getGameAction(keyCode);
        if (gameOver && (action == FIRE || keyCode == KEY_NUM5)) {
            resetGame();
            return;
        }
        if (action == UP && dirY != 1) {
            nextDirX = 0; nextDirY = -1;
        } else if (action == DOWN && dirY != -1) {
            nextDirX = 0; nextDirY = 1;
        } else if (action == LEFT && dirX != 1) {
            nextDirX = -1; nextDirY = 0;
        } else if (action == RIGHT && dirX != -1) {
            nextDirX = 1; nextDirY = 0;
        }
    }

    protected void paint(Graphics g) {
        int w = getWidth();
        int h = getHeight();

        // Retro Nokia dark-green / slate palette
        g.setColor(0x0F172A);
        g.fillRect(0, 0, w, h);

        // Header bar
        g.setColor(0x1E293B);
        g.fillRect(0, 0, w, 18);
        g.setColor(0x4ADE80);
        g.setFont(Font.getFont(Font.FACE_MONOSPACE, Font.STYLE_BOLD, Font.SIZE_SMALL));
        g.drawString("SNAKE", 6, 4, Graphics.LEFT | Graphics.TOP);
        g.setColor(0xF8FAFC);
        g.drawString("SC:" + score + " HI:" + highScore, w - 6, 4, Graphics.RIGHT | Graphics.TOP);

        // Playfield border
        int topY = 18;
        g.setColor(0x334155);
        g.drawRect(0, topY, cols * CELL - 1, rows * CELL - 1);

        // Food
        g.setColor(0xEF4444);
        g.fillArc(foodX * CELL + 1, topY + foodY * CELL + 1, CELL - 2, CELL - 2, 0, 360);

        // Snake segments
        for (int i = length - 1; i >= 0; i--) {
            if (i == 0) {
                g.setColor(0x86EFAC);
            } else {
                g.setColor(0x22C55E);
            }
            g.fillRoundRect(sx[i] * CELL + 1, topY + sy[i] * CELL + 1, CELL - 2, CELL - 2, 4, 4);
        }

        if (gameOver) {
            g.setColor(0x1E293B);
            g.fillRoundRect(w / 2 - 70, h / 2 - 28, 140, 56, 8, 8);
            g.setColor(0xEF4444);
            g.drawRoundRect(w / 2 - 70, h / 2 - 28, 140, 56, 8, 8);
            g.setColor(0xFFFFFF);
            g.drawString("GAME OVER", w / 2, h / 2 - 14, Graphics.HCENTER | Graphics.TOP);
            g.setColor(0x94A3B8);
            g.drawString("Press FIRE", w / 2, h / 2 + 4, Graphics.HCENTER | Graphics.TOP);
        }
    }
}
