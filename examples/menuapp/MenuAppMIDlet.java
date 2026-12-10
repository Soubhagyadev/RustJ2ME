import javax.microedition.midlet.*;
import javax.microedition.lcdui.*;

public class MenuAppMIDlet extends MIDlet implements CommandListener {
    private Display display;
    private List mainMenu;
    private Form infoForm;
    private Command cmdBack;
    private Command cmdExit;
    private Gauge gauge;

    protected void startApp() {
        display = Display.getDisplay(this);
        cmdBack = new Command("Back", Command.BACK, 1);
        cmdExit = new Command("Exit", Command.EXIT, 2);

        mainMenu = new List("J2ME Rust Apps", Choice.IMPLICIT);
        mainMenu.append("System Info", null);
        mainMenu.append("Run Self Test", null);
        mainMenu.addCommand(cmdExit);
        mainMenu.setCommandListener(this);

        infoForm = new Form("System Info");
        infoForm.append(new StringItem("Profile", System.getProperty("microedition.profiles")));
        infoForm.append(new StringItem("Config", System.getProperty("microedition.configuration")));
        gauge = new Gauge("Battery", false, 100, 85);
        infoForm.append(gauge);
        infoForm.addCommand(cmdBack);
        infoForm.setCommandListener(this);

        display.setCurrent(mainMenu);
        System.out.println("MENU_READY:" + System.getProperty("microedition.profiles"));
    }

    protected void pauseApp() {}
    protected void destroyApp(boolean unconditional) {}

    public void commandAction(Command c, Displayable d) {
        if (c == cmdExit) {
            notifyDestroyed();
        } else if (c == cmdBack) {
            display.setCurrent(mainMenu);
        } else if (d == mainMenu) {
            int idx = mainMenu.getSelectedIndex();
            if (idx == 0) {
                System.out.println("OPENED_INFO");
                display.setCurrent(infoForm);
            } else {
                String res = runSelfTest();
                System.out.println("SELFTEST:" + res);
                Alert alert = new Alert("Self Test", res, null, AlertType.INFO);
                display.setCurrent(alert, mainMenu);
            }
        }
    }

    private String runSelfTest() {
        // Test exception handling, arithmetic, string ops, collections
        int caught = 0;
        try {
            int x = 10 / 0;
            caught = x;
        } catch (ArithmeticException e) {
            caught = 42;
        }
        StringBuffer sb = new StringBuffer();
        sb.append("OK:").append(caught);
        return sb.toString();
    }
}
