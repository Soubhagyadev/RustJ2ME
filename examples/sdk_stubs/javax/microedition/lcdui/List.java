package javax.microedition.lcdui;

public class List extends Screen implements Choice {
    public static final Command SELECT_COMMAND = new Command("", Command.SCREEN, 0);
    public List(String title, int listType) {}
    public List(String title, int listType, String[] stringElements, Image[] imageElements) {}
    public int append(String stringPart, Image imagePart) { return 0; }
    public int getSelectedIndex() { return 0; }
    public String getString(int elementNum) { return ""; }
    public int size() { return 0; }
}
