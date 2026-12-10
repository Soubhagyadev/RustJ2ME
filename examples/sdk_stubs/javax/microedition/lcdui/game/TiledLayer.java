package javax.microedition.lcdui.game;

import javax.microedition.lcdui.Graphics;
import javax.microedition.lcdui.Image;

public class TiledLayer extends Layer {
    public TiledLayer(int columns, int rows, Image image, int tileWidth, int tileHeight) {}
    public void setCell(int col, int row, int tileIndex) {}
    public int getCell(int col, int row) { return 0; }
    public void fillCells(int col, int row, int numCols, int numRows, int tileIndex) {}
    public void paint(Graphics g) {}
}
